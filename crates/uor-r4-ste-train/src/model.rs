//! The MatMul-free LM (arXiv 2406.02528; github.com/ridgerchu/matmulfreellm) as float training code.
//!
//! Mirrors the off-repo PyTorch reference `mmf_port.py` (claude-533) tensor for tensor, with the same
//! parameter names, so a checkpoint of either loads in the other. The substitutions that reference made
//! for CHARTER 3.2 are kept: forget gate and SiLU use `z^2 / (1 + z^2)`, the layer lower bounds use
//! `p^2 / sum p^2`, and the loss is the 1.5-entmax Fenchel-Young loss.
//!
//! Training-only (D97, CHARTER 3.14): the ternary layers run as a float matrix product with a
//! straight-through estimator. Nothing here is a serving path.

use candle_core::{DType, Device, Result, Tensor, Var, D};
use std::cell::RefCell;

/// How a `BitLinear` treats its two quantizers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Straight-through: forward uses the quantized value, backward treats the quantizer as identity.
    Ste,
    /// As `Ste`, and remember the two residuals `quant(v) - v` for a later `Frozen` pass.
    Capture,
    /// Add the remembered residuals as constants. This is the smooth function whose true gradient the
    /// straight-through estimator returns, so finite differences can check it.
    Frozen,
}

/// How the recurrence `h_t = f_t * h_{t-1} + i_t` is evaluated.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rec {
    /// One step per position, as the reference does.
    Naive,
    /// Prefix scan over the pairs `(f, i)` in ceil(log2 T) whole-tensor levels; the same values up to
    /// float rounding.
    Scan,
}

/// splitmix64 with a Box-Muller normal, so CPU and GPU runs start from the same numbers.
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / 9_007_199_254_740_992.0
    }
    pub fn normal(&mut self) -> f64 {
        let (a, b) = (self.uniform(), self.uniform());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

pub type Params = Vec<(String, Var)>;

fn new_var(name: &str, data: Vec<f64>, shape: &[usize], dt: DType, dev: &Device, ps: &mut Params) -> Result<Var> {
    let t = Tensor::from_vec(data, shape, &Device::Cpu)?.to_dtype(dt)?.to_device(dev)?;
    let v = Var::from_tensor(&t)?;
    ps.push((name.to_owned(), v.clone()));
    Ok(v)
}

/// `z^2 / (1 + z^2)`: stands in for the reference's sigmoid.
pub fn rgate(z: &Tensor) -> Result<Tensor> {
    let z2 = z.sqr()?;
    &z2 / &(&z2 + 1.0)?
}

/// `x * rgate(x)`: stands in for the reference's SiLU.
pub fn rswish(x: &Tensor) -> Result<Tensor> {
    x * &rgate(x)?
}

pub struct RmsNorm {
    w: Var,
    eps: f64,
}

impl RmsNorm {
    fn new(name: &str, d: usize, eps: f64, dt: DType, dev: &Device, ps: &mut Params) -> Result<Self> {
        Ok(Self { w: new_var(name, vec![1.0; d], &[d], dt, dev, ps)?, eps })
    }
    pub fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let ms = (x.sqr()?.mean_keepdim(D::Minus1)? + self.eps)?;
        x.broadcast_div(&ms.sqrt()?)?.broadcast_mul(self.w.as_tensor())
    }
}

/// 8-bit activation quantizer of the reference (`ops/bitnet.py activation_quant`).
pub fn activation_quant(x: &Tensor) -> Result<Tensor> {
    let scale = (x.abs()?.max_keepdim(D::Minus1)?.maximum(1e-5)?.recip()? * 127.0)?;
    x.broadcast_mul(&scale)?.round()?.clamp(-128.0, 127.0)?.broadcast_div(&scale)
}

/// Ternary weight quantizer of the reference (`ops/bitnet.py weight_quant`): values in
/// `{-s, 0, +s}` with `s = mean |w|`.
pub fn weight_quant(w: &Tensor) -> Result<Tensor> {
    let scale = w.abs()?.mean_all()?.maximum(1e-5)?.recip()?;
    w.broadcast_mul(&scale)?.round()?.clamp(-1.0, 1.0)?.broadcast_div(&scale)
}

pub struct BitLinear {
    w: Var,
    norm: RmsNorm,
    out: usize,
    frozen: RefCell<Option<(Tensor, Tensor)>>,
}

impl BitLinear {
    fn new(name: &str, i: usize, o: usize, w: Vec<f64>, dt: DType, dev: &Device, ps: &mut Params) -> Result<Self> {
        let w = new_var(&format!("{name}.weight"), w, &[o, i], dt, dev, ps)?;
        let norm = RmsNorm::new(&format!("{name}.norm.weight"), i, 1e-8, dt, dev, ps)?;
        Ok(Self { w, norm, out: o, frozen: RefCell::new(None) })
    }
    pub fn forward(&self, x: &Tensor, mode: Mode) -> Result<Tensor> {
        let xn = self.norm.forward(x)?;
        let w = self.w.as_tensor();
        let (ra, rw) = if mode == Mode::Frozen {
            match self.frozen.borrow().as_ref() {
                Some((a, b)) => (a.clone(), b.clone()),
                None => candle_core::bail!("BitLinear: Frozen pass without a Capture pass"),
            }
        } else {
            let (xd, wd) = (xn.detach(), w.detach());
            let r = ((activation_quant(&xd)? - &xd)?, (weight_quant(&wd)? - &wd)?);
            if mode == Mode::Capture {
                *self.frozen.borrow_mut() = Some(r.clone());
            }
            r
        };
        let (xq, wq) = ((&xn + &ra)?, (w + &rw)?);
        let mut dims = xq.dims().to_vec();
        let last = dims.len() - 1;
        let n: usize = dims[..last].iter().product();
        let y = xq.reshape((n, dims[last]))?.matmul(&wq.t()?)?;
        dims[last] = self.out;
        y.reshape(dims)
    }
}

fn normal_vec(rng: &mut Rng, n: usize, std: f64) -> Vec<f64> {
    (0..n).map(|_| rng.normal() * std).collect()
}

/// `h_t = f_t * h_{t-1} + i_t` with `h_{-1} = 0`, over dim 1 of `[B, T, d]`.
pub fn recurrence(f: &Tensor, i: &Tensor, rec: Rec) -> Result<Tensor> {
    let (b, t, d) = f.dims3()?;
    match rec {
        Rec::Naive => {
            let mut h = Tensor::zeros((b, d), f.dtype(), f.device())?;
            let mut out = Vec::with_capacity(t);
            for k in 0..t {
                h = ((f.narrow(1, k, 1)?.squeeze(1)? * &h)? + i.narrow(1, k, 1)?.squeeze(1)?)?;
                out.push(h.clone());
            }
            Tensor::stack(&out, 1)
        }
        Rec::Scan => {
            let (mut ff, mut ii, mut s) = (f.clone(), i.clone(), 1usize);
            while s < t {
                let ones = Tensor::ones((b, s, d), f.dtype(), f.device())?;
                let zeros = Tensor::zeros((b, s, d), f.dtype(), f.device())?;
                let f_prev = Tensor::cat(&[&ones, &ff.narrow(1, 0, t - s)?], 1)?;
                let i_prev = Tensor::cat(&[&zeros, &ii.narrow(1, 0, t - s)?], 1)?;
                ii = ((&ff * &i_prev)? + &ii)?;
                ff = (&ff * &f_prev)?;
                s *= 2;
            }
            Ok(ii)
        }
    }
}

struct Mixer {
    i_proj: BitLinear,
    f_proj: BitLinear,
    g_proj: BitLinear,
    o_proj: BitLinear,
    g_norm: RmsNorm,
}

impl Mixer {
    fn forward(&self, x: &Tensor, lb: Option<&Tensor>, mode: Mode, rec: Rec) -> Result<Tensor> {
        let i = self.i_proj.forward(x, mode)?;
        let mut f = rgate(&self.f_proj.forward(x, mode)?)?;
        if let Some(lb) = lb {
            f = f.broadcast_mul(&lb.affine(-1.0, 1.0)?)?.broadcast_add(lb)?;
        }
        let i = (rswish(&i)? * f.affine(-1.0, 1.0)?)?;
        let o = recurrence(&f, &i, rec)?;
        let o = (self.g_norm.forward(&self.g_proj.forward(x, mode)?)? * rswish(&o)?)?;
        self.o_proj.forward(&o, mode)
    }
}

struct Mlp {
    gate_proj: BitLinear,
    down_proj: BitLinear,
}

impl Mlp {
    fn forward(&self, x: &Tensor, mode: Mode) -> Result<Tensor> {
        let gy = self.gate_proj.forward(x, mode)?.chunk(2, D::Minus1)?;
        self.down_proj.forward(&(rswish(&gy[0])? * &gy[1])?, mode)
    }
}

/// Causal in-context read, no exponential: `w_ij = relu(s_ij)^2 / (eps + sum_j relu(s_ij)^2)` over `j <= i`,
/// `s_ij = q_i . k_j / sqrt(d)`; the output is `sum_j w_ij v_j` through a ternary map. Training-only float; the
/// served form would be bounded integer dots, a square and one division per position (D94).
pub struct ReadHead {
    norm: RmsNorm,
    q: BitLinear,
    k: BitLinear,
    v: BitLinear,
    o: BitLinear,
    d: usize,
    /// Scale of the scores before the square (`UOR_READ_GAIN`, default 1): a small start keeps the read soft.
    gain: f64,
    /// `UOR_READ_SHIFT=1`: the key is computed from the previous position's input (induction-style, Olsson et al.
    /// arXiv 2209.11895), so the key at a value position is the token before it.
    shift: bool,
}

impl ReadHead {
    fn forward(&self, x: &Tensor, mode: Mode) -> Result<Tensor> {
        let (_, t, _) = x.dims3()?;
        let xn = self.norm.forward(x)?;
        let q = self.q.forward(&xn, mode)?;
        let kin = if self.shift {
            let (b, _, d) = xn.dims3()?;
            Tensor::cat(&[&Tensor::zeros((b, 1, d), xn.dtype(), xn.device())?, &xn.narrow(1, 0, t - 1)?], 1)?
        } else {
            xn.clone()
        };
        let k = self.k.forward(&kin, mode)?;
        let v = self.v.forward(&xn, mode)?;
        let s = (q.matmul(&k.transpose(1, 2)?.contiguous()?)? * (self.gain / (self.d as f64).sqrt()))?;
        let mut m = vec![0f32; t * t];
        for i in 0..t {
            for j in 0..=i {
                m[i * t + j] = 1.0;
            }
        }
        let mask = Tensor::from_vec(m, (t, t), x.device())?.to_dtype(x.dtype())?;
        let w = s.relu()?.sqr()?.broadcast_mul(&mask)?;
        let den = (w.sum_keepdim(D::Minus1)? + 1e-6)?;
        self.o.forward(&w.broadcast_div(&den)?.matmul(&v)?, mode)
    }
}

struct Block {
    attn_norm: RmsNorm,
    attn: Mixer,
    read: Option<ReadHead>,
    mlp_norm: RmsNorm,
    mlp: Mlp,
}

pub struct Model {
    pub vocab: usize,
    pub d: usize,
    pub layers: usize,
    embeddings: Var,
    lower_bounds: Var,
    blocks: Vec<Block>,
    norm: RmsNorm,
    lm_head: BitLinear,
    pub params: Params,
}

/// Width of the channel mixer: `int(d * 4 * 2 / 3)` rounded up to a multiple of 256, as the reference.
pub fn mlp_inter(d: usize) -> usize {
    256 * ((d * 8 / 3 + 255) / 256)
}

impl Model {
    /// Reference initialisation: normal 0.02 for embeddings, head and channel mixer; Xavier uniform with
    /// gain 2^-2.5 for the four token-mixer matrices; `o_proj` and `down_proj` divided by sqrt(2 L).
    pub fn new(vocab: usize, d: usize, layers: usize, seed: u64, dt: DType, dev: &Device) -> Result<Self> {
        Self::new_read(vocab, d, layers, seed, dt, dev, false)
    }

    /// As `new`; with `read` every block gets a causal in-context `ReadHead` after the mixer (not part of the
    /// port, so such a model has no counterpart in the reference).
    pub fn new_read(vocab: usize, d: usize, layers: usize, seed: u64, dt: DType, dev: &Device, read: bool) -> Result<Self> {
        let mut rng = Rng(seed);
        let mut ps: Params = Vec::new();
        let embeddings = new_var("embeddings.weight", normal_vec(&mut rng, vocab * d, 0.02), &[vocab, d], dt, dev, &mut ps)?;
        let lower_bounds = new_var("lower_bounds", vec![1.0; layers * d], &[layers, d], dt, dev, &mut ps)?;
        let inter = mlp_inter(d);
        let depth = (2.0 * layers as f64).sqrt();
        let bound = 2f64.powf(-2.5) * (6.0 / (2 * d) as f64).sqrt();
        let mut blocks = Vec::with_capacity(layers);
        for l in 0..layers {
            let p = format!("layers.{l}");
            let attn_norm = RmsNorm::new(&format!("{p}.attn_norm.weight"), d, 1e-6, dt, dev, &mut ps)?;
            let mut xav = |rng: &mut Rng, div: f64| -> Vec<f64> { (0..d * d).map(|_| (2.0 * rng.uniform() - 1.0) * bound / div).collect() };
            let wi = xav(&mut rng, 1.0);
            let wf = xav(&mut rng, 1.0);
            let wg = xav(&mut rng, 1.0);
            let wo = xav(&mut rng, depth);
            let attn = Mixer {
                i_proj: BitLinear::new(&format!("{p}.attn.i_proj"), d, d, wi, dt, dev, &mut ps)?,
                f_proj: BitLinear::new(&format!("{p}.attn.f_proj"), d, d, wf, dt, dev, &mut ps)?,
                g_proj: BitLinear::new(&format!("{p}.attn.g_proj"), d, d, wg, dt, dev, &mut ps)?,
                o_proj: BitLinear::new(&format!("{p}.attn.o_proj"), d, d, wo, dt, dev, &mut ps)?,
                g_norm: RmsNorm::new(&format!("{p}.attn.g_norm.weight"), d, 1e-6, dt, dev, &mut ps)?,
            };
            let read = if read {
                let mut w = |rng: &mut Rng, div: f64| -> Vec<f64> { (0..d * d).map(|_| (2.0 * rng.uniform() - 1.0) * bound / div).collect() };
                let (wq, wk, wv, wo) = (w(&mut rng, 1.0), w(&mut rng, 1.0), w(&mut rng, 1.0), w(&mut rng, depth));
                Some(ReadHead {
                    norm: RmsNorm::new(&format!("{p}.read.norm.weight"), d, 1e-6, dt, dev, &mut ps)?,
                    q: BitLinear::new(&format!("{p}.read.q_proj"), d, d, wq, dt, dev, &mut ps)?,
                    k: BitLinear::new(&format!("{p}.read.k_proj"), d, d, wk, dt, dev, &mut ps)?,
                    v: BitLinear::new(&format!("{p}.read.v_proj"), d, d, wv, dt, dev, &mut ps)?,
                    o: BitLinear::new(&format!("{p}.read.o_proj"), d, d, wo, dt, dev, &mut ps)?,
                    d,
                    gain: std::env::var("UOR_READ_GAIN").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
                    shift: std::env::var("UOR_READ_SHIFT").map_or(false, |v| v == "1"),
                })
            } else {
                None
            };
            let mlp_norm = RmsNorm::new(&format!("{p}.mlp_norm.weight"), d, 1e-6, dt, dev, &mut ps)?;
            let wgate = normal_vec(&mut rng, 2 * inter * d, 0.02);
            let wdown = normal_vec(&mut rng, d * inter, 0.02 / depth);
            let mlp = Mlp {
                gate_proj: BitLinear::new(&format!("{p}.mlp.gate_proj"), d, 2 * inter, wgate, dt, dev, &mut ps)?,
                down_proj: BitLinear::new(&format!("{p}.mlp.down_proj"), inter, d, wdown, dt, dev, &mut ps)?,
            };
            blocks.push(Block { attn_norm, attn, read, mlp_norm, mlp });
        }
        let norm = RmsNorm::new("norm.weight", d, 1e-6, dt, dev, &mut ps)?;
        let lm_head = BitLinear::new("lm_head", d, vocab, normal_vec(&mut rng, vocab * d, 0.02), dt, dev, &mut ps)?;
        Ok(Self { vocab, d, layers, embeddings, lower_bounds, blocks, norm, lm_head, params: ps })
    }

    pub fn param_count(&self) -> usize {
        self.params.iter().map(|(_, v)| v.elem_count()).sum()
    }

    /// `ids` is `[B, T]` u32; the result is `[B, T, vocab]`.
    pub fn forward(&self, ids: &Tensor, mode: Mode, rec: Rec) -> Result<Tensor> {
        let (b, t) = ids.dims2()?;
        let mut h = self.embeddings.as_tensor().embedding(&ids.flatten_all()?)?.reshape((b, t, self.d))?;
        let p2 = self.lower_bounds.as_tensor().sqr()?;
        let lb = p2.broadcast_div(&p2.sum_keepdim(0)?)?;
        let lb = lb.cumsum(0)?.broadcast_sub(&lb.narrow(0, 0, 1)?)?;
        for (l, blk) in self.blocks.iter().enumerate() {
            let bound = if l > 0 { Some(lb.narrow(0, l, 1)?.squeeze(0)?) } else { None };
            let a = blk.attn.forward(&blk.attn_norm.forward(&h)?, bound.as_ref(), mode, rec)?;
            let mut res = (a + &h)?;
            if let Some(r) = &blk.read {
                res = (&res + r.forward(&res, mode)?)?;
            }
            h = (&res + blk.mlp.forward(&blk.mlp_norm.forward(&res)?, mode)?)?;
        }
        self.lm_head.forward(&self.norm.forward(&h)?, mode)
    }
}

/// Exact 1.5-entmax over the last dim of `[N, V]` (Peters, Niculae, Martins 2019), sort based. Returns
/// `r = max(z' - tau, 0)` with `z' = (z - max z) / 2`; the distribution is `r^2`.
pub fn entmax15_root(z: &Tensor) -> Result<Tensor> {
    let n = z.dim(D::Minus1)?;
    let z = (z.broadcast_sub(&z.max_keepdim(D::Minus1)?)? * 0.5)?;
    let (zs, _) = z.sort_last_dim(false)?;
    let k = Tensor::arange(1u32, n as u32 + 1, z.device())?.to_dtype(z.dtype())?;
    let mean = zs.cumsum(D::Minus1)?.broadcast_div(&k)?;
    let mean_sq = zs.sqr()?.cumsum(D::Minus1)?.broadcast_div(&k)?;
    let ss = (mean_sq - mean.sqr()?)?.broadcast_mul(&k)?;
    let delta = ss.affine(-1.0, 1.0)?.broadcast_div(&k)?.relu()?;
    let tau = (&mean - delta.sqrt()?)?;
    let support = tau.le(&zs)?.to_dtype(z.dtype())?.sum_keepdim(D::Minus1)?;
    let tau_star = tau.gather(&(support - 1.0)?.to_dtype(DType::U32)?, D::Minus1)?;
    z.broadcast_sub(&tau_star)?.relu()
}

/// Fenchel-Young loss of 1.5-entmax, mean over rows; its gradient in `z` is `p - onehot(y)`.
/// `z` is `[N, V]`, `y` is `[N]` u32. The distribution is computed without a graph, as the reference.
pub fn entmax15_loss(z: &Tensor, y: &Tensor, chunk: usize) -> Result<Tensor> {
    let n = z.dim(0)?;
    let mut tot = Tensor::zeros((), z.dtype(), z.device())?;
    let mut a = 0;
    while a < n {
        let len = chunk.min(n - a);
        let (zc, yc) = (z.narrow(0, a, len)?, y.narrow(0, a, len)?);
        let r = entmax15_root(&zc.detach())?;
        let p = r.sqr()?;
        let konst = (&p * &r)?.sum_all()?.affine(-1.0 / 0.75, len as f64 / 0.75)?;
        let part = (((&p * &zc)?.sum_all()? - zc.gather(&yc.unsqueeze(1)?, 1)?.sum_all()?)? + konst)?;
        tot = (tot + part)?;
        a += len;
    }
    tot / n as f64
}

/// A scalar tensor of any float dtype as f64.
pub fn scalar(t: &Tensor) -> Result<f64> {
    t.to_dtype(DType::F64)?.to_scalar::<f64>()
}

/// AdamW with zero weight decay (the reference's setting), plus its global gradient-norm clip.
pub struct AdamW {
    m: Vec<Tensor>,
    v: Vec<Tensor>,
    t: i32,
    pub b1: f64,
    pub b2: f64,
    pub eps: f64,
    pub clip: f64,
}

impl AdamW {
    pub fn new(ps: &Params) -> Result<Self> {
        let z = |v: &Var| v.zeros_like();
        Ok(Self {
            m: ps.iter().map(|(_, v)| z(v)).collect::<Result<_>>()?,
            v: ps.iter().map(|(_, v)| z(v)).collect::<Result<_>>()?,
            t: 0,
            b1: 0.9,
            b2: 0.95,
            eps: 1e-8,
            clip: 1.0,
        })
    }
    /// One update from `loss`; returns the gradient norm before clipping.
    pub fn step(&mut self, ps: &Params, loss: &Tensor, lr: f64) -> Result<f64> {
        let grads = loss.backward()?;
        let mut sq = Vec::new();
        for (_, v) in ps {
            if let Some(g) = grads.get(v) {
                sq.push(g.sqr()?.sum_all()?);
            }
        }
        let gn = scalar(&Tensor::stack(&sq, 0)?.sum_all()?)?.sqrt();
        let c = if gn > self.clip { self.clip / (gn + 1e-6) } else { 1.0 };
        self.t += 1;
        let (bc1, bc2) = (1.0 - self.b1.powi(self.t), 1.0 - self.b2.powi(self.t));
        for (k, (_, v)) in ps.iter().enumerate() {
            if let Some(g) = grads.get(v) {
                let g = (g * c)?;
                self.m[k] = ((&self.m[k] * self.b1)? + (&g * (1.0 - self.b1))?)?;
                self.v[k] = ((&self.v[k] * self.b2)? + (g.sqr()? * (1.0 - self.b2))?)?;
                let den = ((&self.v[k] / bc2)?.sqrt()? + self.eps)?;
                let upd = ((&self.m[k] / bc1)? / den)?;
                v.set(&(v.as_tensor() - (upd * lr)?)?)?;
            }
        }
        Ok(gn)
    }
}
