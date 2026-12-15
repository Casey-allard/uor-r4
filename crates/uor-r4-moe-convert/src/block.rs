//! One Qwen3.6-35B-A3B text decoder layer, reference and converted, from one code path.
//!
//! Reference: `transformers` `models/qwen3_5_moe/modeling_qwen3_5_moe.py` (main, fetched 8 Dec 2026):
//! `Qwen3_5MoeGatedDeltaNet`, `Qwen3_5MoeAttention`, `Qwen3_5MoeSparseMoeBlock`,
//! `Qwen3_5MoeRMSNorm` (zero-centred, `1 + w`), `Qwen3_5MoeRMSNormGated` (plain `w`, SiLU gate),
//! `torch_recurrent_gated_delta_rule`, and partial RoPE (64 of 256 dims, theta 1e7; text-only
//! positions make the interleaved mRoPE sections identical).

use candle_core::safetensors::MmapedSafetensors;
use candle_core::{DType, Device, Result, Tensor, Var, D};

use crate::hopf::WCode;
use crate::pwl::Pwl;

pub const HID: usize = 2048;
pub const LAYERS: usize = 40;
pub const VOCAB: usize = 248_320;
const EPS: f64 = 1e-6;
// Full attention.
const AH: usize = 16;
const AKV: usize = 2;
const AD: usize = 256;
const ROT: usize = 64;
const THETA: f64 = 1e7;
// Gated DeltaNet.
const NK: usize = 16;
const NV: usize = 32;
const DK: usize = 128;
const DV: usize = 128;
const CONV: usize = 2 * NK * DK + NV * DV; // 8192
const KW: usize = 4;
// MoE.
const NE: usize = 256;
const TOPK: usize = 8;
const FF: usize = 512;
/// Masked attention score; far below any real score, small enough for f32 sums of squares.
const MASK: f64 = -1e4;

/// Which replacements are on. All off: the reference.
#[derive(Clone, Copy, Debug, Default)]
pub struct Repl {
    /// Linear weights rounded to {-1, 0, 1} with a scale per 128-wide input group (absmean);
    /// router, shared-expert gate and conv taps to int8 per row.
    pub tern: bool,
    /// Linear inputs rounded to int8 with a scale per 32-wide block (absmax).
    pub act8: bool,
    /// Sigmoid, SiLU and the DeltaNet decay as piecewise-linear tables.
    pub pwl: bool,
    /// Router weights: entmax-1.5 over the top-8 logits instead of softmax.
    pub router: bool,
    /// Attention rows: entmax-1.5 instead of softmax.
    pub attn: bool,
    /// Linear weights coded once at load ([`WCode`]: Hopf blocks or rotated scalar), in place of
    /// `tern`; router, shared-expert gate and conv taps to int8 per row, as with `tern`.
    pub wcode: Option<WCode>,
}

impl Repl {
    pub fn all() -> Self {
        Self {
            tern: true,
            act8: true,
            pwl: true,
            router: true,
            attn: true,
            wcode: None,
        }
    }
    /// Router, shared-expert gate and conv taps are int8.
    fn int8_side(&self) -> bool {
        self.tern || self.wcode.is_some()
    }
}

pub struct DeltaW {
    pub qkv: Tensor,
    pub z: Tensor,
    pub b: Tensor,
    pub a: Tensor,
    pub out: Tensor,
    /// `[CONV, KW]`
    pub conv: Tensor,
    /// `[NV]`
    pub dt_bias: Tensor,
    /// `[DV]`
    pub norm: Tensor,
    /// exp(A_log), per value head; a constant baked into the decay table.
    pub a_exp: Vec<f64>,
}

pub struct AttnW {
    pub q: Tensor,
    pub k: Tensor,
    pub v: Tensor,
    pub o: Tensor,
    pub q_norm: Tensor,
    pub k_norm: Tensor,
}

pub enum Mixer {
    Delta(DeltaW),
    Attn(AttnW),
}

pub struct MoeW {
    pub router: Tensor,
    /// Per expert, `[2*FF, HID]` (gate rows then up rows).
    pub gate_up: Vec<Tensor>,
    /// Per expert, `[HID, FF]`.
    pub down: Vec<Tensor>,
    pub sh_gate: Tensor,
    pub sh_up: Tensor,
    pub sh_down: Tensor,
    /// `[1, HID]`
    pub sh_g: Tensor,
}

pub struct Block {
    pub layer: usize,
    pub in_norm: Tensor,
    pub post_norm: Tensor,
    pub mixer: Mixer,
    pub moe: MoeW,
    /// Per attention head entmax scale (`[AH]`), and the router's (`[1]`).
    pub attn_t: Tensor,
    pub router_t: Tensor,
    pub repl: Repl,
    sig: Pwl,
    decay: Option<Pwl>,
    dev: Device,
}

pub struct Store {
    st: MmapedSafetensors,
    pub dev: Device,
}

impl Store {
    pub fn open(dir: &std::path::Path, dev: &Device) -> Result<Self> {
        let mut files: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "safetensors"))
            .collect();
        files.sort();
        let st = unsafe { MmapedSafetensors::multi(&files)? };
        Ok(Self {
            st,
            dev: dev.clone(),
        })
    }

    pub fn get(&self, name: &str) -> Result<Tensor> {
        self.st.load(name, &self.dev)?.to_dtype(DType::F32)
    }

    fn lm(&self, name: &str) -> Result<Tensor> {
        self.get(&format!("model.language_model.{name}"))
    }

    pub fn embed(&self) -> Result<Tensor> {
        self.lm("embed_tokens.weight")
    }
    pub fn final_norm(&self) -> Result<Tensor> {
        self.lm("norm.weight")
    }
    pub fn lm_head(&self) -> Result<Tensor> {
        self.get("lm_head.weight")
    }

    pub fn block(&self, l: usize, repl: Repl) -> Result<Block> {
        let raw = |n: &str| self.lm(&format!("layers.{l}.{n}"));
        // Linear weights pass through the weight code, if one is on.
        let wc = |t: Tensor| match repl.wcode {
            Some(c) => c.apply(&t),
            None => Ok(t),
        };
        let p = raw;
        let pw = |n: &str| wc(raw(n)?);
        let mixer = if l % 4 == 3 {
            Mixer::Attn(AttnW {
                q: pw("self_attn.q_proj.weight")?,
                k: pw("self_attn.k_proj.weight")?,
                v: pw("self_attn.v_proj.weight")?,
                o: pw("self_attn.o_proj.weight")?,
                q_norm: p("self_attn.q_norm.weight")?,
                k_norm: p("self_attn.k_norm.weight")?,
            })
        } else {
            let a_log: Vec<f32> = p("linear_attn.A_log")?.to_vec1()?;
            Mixer::Delta(DeltaW {
                qkv: pw("linear_attn.in_proj_qkv.weight")?,
                z: pw("linear_attn.in_proj_z.weight")?,
                b: pw("linear_attn.in_proj_b.weight")?,
                a: pw("linear_attn.in_proj_a.weight")?,
                out: pw("linear_attn.out_proj.weight")?,
                conv: p("linear_attn.conv1d.weight")?.reshape((CONV, KW))?,
                dt_bias: p("linear_attn.dt_bias")?,
                norm: p("linear_attn.norm.weight")?,
                a_exp: a_log.iter().map(|&x| (x as f64).exp()).collect(),
            })
        };
        let gu = p("mlp.experts.gate_up_proj")?;
        let dn = p("mlp.experts.down_proj")?;
        let moe = MoeW {
            router: p("mlp.gate.weight")?,
            gate_up: (0..NE).map(|e| wc(gu.get(e)?)).collect::<Result<_>>()?,
            down: (0..NE).map(|e| wc(dn.get(e)?)).collect::<Result<_>>()?,
            sh_gate: pw("mlp.shared_expert.gate_proj.weight")?,
            sh_up: pw("mlp.shared_expert.up_proj.weight")?,
            sh_down: pw("mlp.shared_expert.down_proj.weight")?,
            sh_g: p("mlp.shared_expert_gate.weight")?,
        };
        let decay = match &mixer {
            Mixer::Delta(d) => Some(Pwl::decay(&d.a_exp, &self.dev)?),
            Mixer::Attn(_) => None,
        };
        Ok(Block {
            layer: l,
            in_norm: p("input_layernorm.weight")?,
            post_norm: p("post_attention_layernorm.weight")?,
            mixer,
            moe,
            attn_t: Tensor::ones(AH, DType::F32, &self.dev)?,
            router_t: Tensor::ones(1, DType::F32, &self.dev)?,
            repl,
            sig: Pwl::sigmoid(&self.dev)?,
            decay,
            dev: self.dev.clone(),
        })
    }
}

/// `w + (q - w).detach()`: forward `q`, gradient straight through to `w`.
fn ste(w: &Tensor, q: &Tensor) -> Result<Tensor> {
    w + (q - w)?.detach()
}

/// Ternary with an absmean scale per 128-wide input group.
pub fn tern(w: &Tensor) -> Result<Tensor> {
    let (o, i) = w.dims2()?;
    let g = w.reshape((o, i / 128, 128))?;
    let s = g.abs()?.mean_keepdim(2)?.clamp(1e-8, f64::MAX)?;
    let q = g
        .broadcast_div(&s)?
        .round()?
        .clamp(-1.0, 1.0)?
        .broadcast_mul(&s)?
        .reshape((o, i))?;
    ste(w, &q)
}

/// int8 with an absmax scale per row.
pub fn int8_rows(w: &Tensor) -> Result<Tensor> {
    let s = w
        .abs()?
        .max_keepdim(D::Minus1)?
        .affine(1.0 / 127.0, 0.0)?
        .clamp(1e-12, f64::MAX)?;
    let q = w.broadcast_div(&s)?.round()?.broadcast_mul(&s)?;
    ste(w, &q)
}

/// int8 activations with an absmax scale per 32-wide block of the last dimension.
pub fn act8(x: &Tensor) -> Result<Tensor> {
    let dims = x.dims().to_vec();
    let d = *dims.last().unwrap();
    let n = x.elem_count() / d;
    let g = x.reshape((n, d / 32, 32))?;
    let s = g
        .abs()?
        .max_keepdim(2)?
        .affine(1.0 / 127.0, 0.0)?
        .clamp(1e-12, f64::MAX)?;
    let q = g
        .broadcast_div(&s)?
        .round()?
        .broadcast_mul(&s)?
        .reshape(dims)?;
    ste(x, &q)
}

/// Exact entmax-1.5 over the last dimension (Peters, Niculae and Martins 2019, sort-based):
/// p = [x/2 - tau]_+^2 with tau chosen so p sums to 1. The support is found by sorting, without
/// gradient; tau is then recomputed in closed form over that fixed support,
/// tau = s1/k - sqrt((1 - (s2 - s1^2/k)) / k), so the gradient is the exact entmax-1.5 Jacobian.
pub fn entmax15(x: &Tensor) -> Result<Tensor> {
    let z = x.affine(0.5, 0.0)?;
    let n = z.dim(D::Minus1)?;
    let zd = z.detach();
    let mx = zd.max_keepdim(D::Minus1)?;
    // Shifted by the (detached) row maximum: the same tau up to the shift, without f32 cancellation.
    let zg = z.broadcast_sub(&mx)?;
    let zs = zd.broadcast_sub(&mx)?.contiguous()?;
    let (srt, _) = zs.sort_last_dim(false)?;
    let k = Tensor::arange(1u32, n as u32 + 1, x.device())?.to_dtype(DType::F32)?;
    let mean = srt.cumsum(D::Minus1)?.broadcast_div(&k)?;
    let meansq = srt.sqr()?.cumsum(D::Minus1)?.broadcast_div(&k)?;
    let ss = (meansq - mean.sqr()?)?.broadcast_mul(&k)?;
    let delta = ss.affine(-1.0, 1.0)?.broadcast_div(&k)?.relu()?;
    let tau = (&mean - delta.sqrt()?)?;
    let support = tau.le(&srt)?.to_dtype(DType::F32)?.sum_keepdim(D::Minus1)?;
    let kstar = support
        .affine(1.0, -1.0)?
        .clamp(0.0, (n - 1) as f64)?
        .to_dtype(DType::U32)?
        .contiguous()?;
    let tau_d = tau.contiguous()?.gather(&kstar, D::Minus1)?;
    let m = zs.broadcast_gt(&tau_d)?.to_dtype(DType::F32)?;
    let k = m.sum_keepdim(D::Minus1)?;
    let s1 = (&zg * &m)?.sum_keepdim(D::Minus1)?;
    let s2 = (zg.sqr()? * &m)?.sum_keepdim(D::Minus1)?;
    let mean = (&s1 / &k)?;
    let var = (s2 - (s1.sqr()? / &k)?)?;
    let tau = (&mean
        - (var.affine(-1.0, 1.0)? / &k)?
            .clamp(1e-12, f64::MAX)?
            .sqrt()?)?;
    let p = zg.broadcast_sub(&tau)?.relu()?.sqr()?;
    let s = p.sum_keepdim(D::Minus1)?;
    p.broadcast_div(&s)
}

/// RMSNorm over the last dimension; `zc` is Qwen's zero-centred form (`1 + w`).
fn rmsnorm(x: &Tensor, w: &Tensor, zc: bool) -> Result<Tensor> {
    let ms = x.sqr()?.mean_keepdim(D::Minus1)?;
    let y = x.broadcast_div(&(ms + EPS)?.sqrt()?)?;
    if zc {
        y.broadcast_mul(&(w + 1.0)?)
    } else {
        y.broadcast_mul(w)
    }
}

/// The model's final norm (zero-centred RMSNorm).
pub fn final_norm(x: &Tensor, w: &Tensor) -> Result<Tensor> {
    rmsnorm(x, w, true)
}

fn softplus(x: &Tensor) -> Result<Tensor> {
    x.relu()? + (x.abs()?.neg()?.exp()? + 1.0)?.log()?
}

fn l2norm(x: &Tensor) -> Result<Tensor> {
    let n = (x.sqr()?.sum_keepdim(D::Minus1)? + 1e-6)?.sqrt()?;
    x.broadcast_div(&n)
}

/// Text-only RoPE tables `[t, ROT]`: cos and sin of cat(freqs, freqs).
fn rope(t: usize, dev: &Device) -> Result<(Tensor, Tensor)> {
    let half = ROT / 2;
    let mut c = Vec::with_capacity(t * ROT);
    let mut s = Vec::with_capacity(t * ROT);
    for p in 0..t {
        for j in 0..ROT {
            let i = j % half;
            let f = p as f64 / THETA.powf(2.0 * i as f64 / ROT as f64);
            c.push(f.cos() as f32);
            s.push(f.sin() as f32);
        }
    }
    Ok((
        Tensor::from_vec(c, (t, ROT), dev)?,
        Tensor::from_vec(s, (t, ROT), dev)?,
    ))
}

/// `x [t, heads, AD]`: rotate the first ROT dims.
fn apply_rope(x: &Tensor, cos: &Tensor, sin: &Tensor) -> Result<Tensor> {
    let (t, h, _) = x.dims3()?;
    let r = x.narrow(2, 0, ROT)?;
    let pass = x.narrow(2, ROT, AD - ROT)?;
    let half = ROT / 2;
    let rh = Tensor::cat(&[r.narrow(2, half, half)?.neg()?, r.narrow(2, 0, half)?], 2)?;
    let cos = cos.reshape((t, 1, ROT))?;
    let sin = sin.reshape((t, 1, ROT))?;
    let r = (r.broadcast_mul(&cos)? + rh.broadcast_mul(&sin)?)?;
    let _ = h;
    Tensor::cat(&[r, pass], 2)
}

impl Block {
    fn lin(&self, x: &Tensor, w: &Tensor) -> Result<Tensor> {
        let x = if self.repl.act8 { act8(x)? } else { x.clone() };
        let w = if self.repl.tern { tern(w)? } else { w.clone() };
        x.matmul(&w.t()?)
    }

    /// Router and shared-expert gate: int8 weights (bounded integer dot products, §3.3).
    fn lin8(&self, x: &Tensor, w: &Tensor) -> Result<Tensor> {
        let x = if self.repl.act8 { act8(x)? } else { x.clone() };
        let w = if self.repl.int8_side() {
            int8_rows(w)?
        } else {
            w.clone()
        };
        x.matmul(&w.t()?)
    }

    fn sigmoid(&self, x: &Tensor) -> Result<Tensor> {
        if self.repl.pwl {
            self.sig.eval(x)
        } else {
            candle_nn::ops::sigmoid(x)
        }
    }

    fn silu(&self, x: &Tensor) -> Result<Tensor> {
        if self.repl.pwl {
            self.sig.silu(x)
        } else {
            x.silu()
        }
    }

    /// `x [t, HID]` -> `[t, HID]`.
    pub fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let h = rmsnorm(x, &self.in_norm, true)?;
        let m = match &self.mixer {
            Mixer::Delta(d) => self.delta(&h, d)?,
            Mixer::Attn(a) => self.attn(&h, a)?,
        };
        let x = (x + m)?;
        let h = rmsnorm(&x, &self.post_norm, true)?;
        x + self.moe(&h)?
    }

    fn attn(&self, x: &Tensor, w: &AttnW) -> Result<Tensor> {
        let t = x.dim(0)?;
        let qg = self.lin(x, &w.q)?.reshape((t, AH, 2 * AD))?;
        let q = qg.narrow(2, 0, AD)?;
        let gate = qg.narrow(2, AD, AD)?.reshape((t, AH * AD))?;
        let q = rmsnorm(&q, &w.q_norm, true)?;
        let k = rmsnorm(&self.lin(x, &w.k)?.reshape((t, AKV, AD))?, &w.k_norm, true)?;
        let v = self.lin(x, &w.v)?.reshape((t, AKV, AD))?;
        let (cos, sin) = rope(t, &self.dev)?;
        let q = apply_rope(&q, &cos, &sin)?.transpose(0, 1)?.contiguous()?;
        let rep = AH / AKV;
        let expand = |x: Tensor| -> Result<Tensor> {
            x.transpose(0, 1)?
                .unsqueeze(1)?
                .broadcast_as((AKV, rep, t, AD))?
                .reshape((AH, t, AD))
        };
        let k = expand(apply_rope(&k, &cos, &sin)?)?;
        let v = expand(v)?;
        let s = (q.matmul(&k.t()?)? * (1.0 / (AD as f64).sqrt()))?;
        let mask = Tensor::tril2(t, DType::F32, &self.dev)?.affine(-MASK, MASK)?; // 0 on and below the diagonal, MASK above
        let s = s.broadcast_add(&mask)?;
        let p = if self.repl.attn {
            entmax15(&s.broadcast_mul(&self.attn_t.reshape((AH, 1, 1))?)?)?
        } else {
            candle_nn::ops::softmax_last_dim(&s)?
        };
        let o = p.matmul(&v)?.transpose(0, 1)?.reshape((t, AH * AD))?;
        let o = (o * self.sigmoid(&gate)?)?;
        self.lin(&o, &w.o)
    }

    fn delta(&self, x: &Tensor, w: &DeltaW) -> Result<Tensor> {
        let t = x.dim(0)?;
        let qkv = self.lin(x, &w.qkv)?;
        let conv = if self.repl.int8_side() {
            int8_rows(&w.conv)?
        } else {
            w.conv.clone()
        };
        let xp = Tensor::cat(
            &[Tensor::zeros((KW - 1, CONV), DType::F32, &self.dev)?, qkv],
            0,
        )?;
        let mut acc = xp
            .narrow(0, 0, t)?
            .broadcast_mul(&conv.narrow(1, 0, 1)?.t()?)?;
        for j in 1..KW {
            acc = (acc
                + xp.narrow(0, j, t)?
                    .broadcast_mul(&conv.narrow(1, j, 1)?.t()?)?)?;
        }
        let c = self.silu(&acc)?;
        let rep = |x: Tensor| -> Result<Tensor> {
            x.reshape((t, NK, 1, DK))?
                .broadcast_as((t, NK, NV / NK, DK))?
                .reshape((t, NV, DK))
        };
        let q = rep(c.narrow(1, 0, NK * DK)?)?;
        let k = rep(c.narrow(1, NK * DK, NK * DK)?)?;
        let v = c.narrow(1, 2 * NK * DK, NV * DV)?.reshape((t, NV, DV))?;
        let q = (l2norm(&q)? * (1.0 / (DK as f64).sqrt()))?;
        let k = l2norm(&k)?;
        let z = self.lin(x, &w.z)?.reshape((t, NV, DV))?;
        let beta = self.sigmoid(&self.lin(x, &w.b)?)?;
        let u = self.lin(x, &w.a)?.broadcast_add(&w.dt_bias)?;
        let decay = if self.repl.pwl {
            self.decay.as_ref().unwrap().eval(&u)?
        } else {
            let a = Tensor::from_vec(
                w.a_exp.iter().map(|&v| v as f32).collect::<Vec<_>>(),
                NV,
                &self.dev,
            )?;
            softplus(&u)?.broadcast_mul(&a)?.neg()?.exp()?
        };
        let mut s = Tensor::zeros((NV, DK, DV), DType::F32, &self.dev)?;
        let mut outs = Vec::with_capacity(t);
        for i in 0..t {
            let (qt, kt, vt) = (q.get(i)?, k.get(i)?, v.get(i)?);
            s = s.broadcast_mul(&decay.get(i)?.reshape((NV, 1, 1))?)?;
            let mem = kt.unsqueeze(1)?.matmul(&s)?.squeeze(1)?;
            let d = (vt - mem)?.broadcast_mul(&beta.get(i)?.reshape((NV, 1))?)?;
            s = (s + kt.unsqueeze(2)?.matmul(&d.unsqueeze(1)?)?)?;
            outs.push(qt.unsqueeze(1)?.matmul(&s)?.squeeze(1)?);
        }
        let core = Tensor::stack(&outs, 0)?;
        let core = (rmsnorm(&core, &w.norm, false)? * self.silu(&z)?)?;
        self.lin(&core.reshape((t, NV * DV))?, &w.out)
    }

    fn moe(&self, x: &Tensor) -> Result<Tensor> {
        let n = x.dim(0)?;
        let m = &self.moe;
        let sh = (self.silu(&self.lin(x, &m.sh_gate)?)? * self.lin(x, &m.sh_up)?)?;
        let sh = self.lin(&sh, &m.sh_down)?;
        let sg = self.sigmoid(&self.lin8(x, &m.sh_g)?)?;
        let logits = self.lin8(x, &m.router)?;
        let idx = logits
            .detach()
            .contiguous()?
            .arg_sort_last_dim(false)?
            .narrow(1, 0, TOPK)?
            .contiguous()?;
        let top = logits.contiguous()?.gather(&idx, 1)?;
        let wts = if self.repl.router {
            entmax15(&top.broadcast_mul(&self.router_t)?)?
        } else {
            candle_nn::ops::softmax_last_dim(&top)?
        };
        let wflat = wts.flatten_all()?;
        let iv: Vec<Vec<u32>> = idx.to_vec2()?;
        let mut tok: Vec<Vec<u32>> = vec![Vec::new(); NE];
        let mut pos: Vec<Vec<u32>> = vec![Vec::new(); NE];
        for (r, row) in iv.iter().enumerate() {
            for (j, &e) in row.iter().enumerate() {
                tok[e as usize].push(r as u32);
                pos[e as usize].push((r * TOPK + j) as u32);
            }
        }
        let mut out = Tensor::zeros((n, HID), DType::F32, &self.dev)?;
        for e in 0..NE {
            if tok[e].is_empty() {
                continue;
            }
            let ti = Tensor::new(tok[e].as_slice(), &self.dev)?;
            let pi = Tensor::new(pos[e].as_slice(), &self.dev)?;
            let xs = x.index_select(&ti, 0)?;
            let gu = self.lin(&xs, &m.gate_up[e])?;
            let h = (self.silu(&gu.narrow(1, 0, FF)?)? * gu.narrow(1, FF, FF)?)?;
            let y = self.lin(&h, &m.down[e])?;
            let y = y.broadcast_mul(&wflat.index_select(&pi, 0)?.unsqueeze(1)?)?;
            out = out.index_add(&ti, &y, 0)?;
        }
        out + sh.broadcast_mul(&sg)?
    }

    /// Turn every weight into a trainable `Var`: (weights, per-block scalars).
    pub fn make_trainable(&mut self) -> Result<(Vec<Var>, Vec<Var>)> {
        fn v(t: &mut Tensor, out: &mut Vec<Var>) -> Result<()> {
            let var = Var::from_tensor(&t.contiguous()?)?;
            *t = var.as_tensor().clone();
            out.push(var);
            Ok(())
        }
        let mut w = Vec::new();
        let mut s = Vec::new();
        v(&mut self.in_norm, &mut w)?;
        v(&mut self.post_norm, &mut w)?;
        match &mut self.mixer {
            Mixer::Delta(d) => {
                for t in [
                    &mut d.qkv,
                    &mut d.z,
                    &mut d.b,
                    &mut d.a,
                    &mut d.out,
                    &mut d.conv,
                    &mut d.dt_bias,
                    &mut d.norm,
                ] {
                    v(t, &mut w)?;
                }
            }
            Mixer::Attn(a) => {
                for t in [
                    &mut a.q,
                    &mut a.k,
                    &mut a.v,
                    &mut a.o,
                    &mut a.q_norm,
                    &mut a.k_norm,
                ] {
                    v(t, &mut w)?;
                }
            }
        }
        let m = &mut self.moe;
        for t in [
            &mut m.router,
            &mut m.sh_gate,
            &mut m.sh_up,
            &mut m.sh_down,
            &mut m.sh_g,
        ] {
            v(t, &mut w)?;
        }
        for t in m.gate_up.iter_mut().chain(m.down.iter_mut()) {
            v(t, &mut w)?;
        }
        v(&mut self.attn_t, &mut s)?;
        v(&mut self.router_t, &mut s)?;
        Ok((w, s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entmax15_matches_its_definition_and_is_sparse() {
        let dev = Device::Cpu;
        let x = Tensor::new(&[[2.0f32, 1.6, 0.0, -2.0], [0.5, 0.5, 0.5, 0.5]], &dev).unwrap();
        let p: Vec<Vec<f32>> = entmax15(&x).unwrap().to_vec2().unwrap();
        for row in &p {
            let s: f32 = row.iter().sum();
            assert!((s - 1.0).abs() < 1e-5, "sum {s}");
        }
        // Row 0: z = x/2 = [1, 0.8, 0, -1]; support {1, 0.8}: (1-tau)^2 + (0.8-tau)^2 = 1 gives
        // tau = 0.2, so p = [0.64, 0.36, 0, 0].
        assert!((p[0][0] - 0.64).abs() < 1e-5, "{:?}", p[0]);
        assert!((p[0][1] - 0.36).abs() < 1e-5, "{:?}", p[0]);
        assert_eq!(p[0][2], 0.0);
        assert_eq!(p[0][3], 0.0);
        for v in &p[1] {
            assert!((v - 0.25).abs() < 1e-5);
        }
    }

    #[test]
    fn tern_and_act8_round_as_specified() {
        let dev = Device::Cpu;
        let mut v = vec![0.0f32; 128];
        v[0] = 1.0;
        v[1] = -0.5;
        v[2] = 0.005; // 0.005 / absmean = 0.43 rounds to 0
        let w = Tensor::from_vec(v, (1, 128), &dev).unwrap();
        let q: Vec<f32> = tern(&w).unwrap().flatten_all().unwrap().to_vec1().unwrap();
        let s = 1.505f32 / 128.0; // absmean
        assert!((q[0] - s).abs() < 1e-7 && (q[1] + s).abs() < 1e-7 && q[2] == 0.0);
        let x =
            Tensor::from_vec((0..32).map(|i| i as f32).collect::<Vec<_>>(), (1, 32), &dev).unwrap();
        let y: Vec<f32> = act8(&x).unwrap().flatten_all().unwrap().to_vec1().unwrap();
        assert!((y[31] - 31.0).abs() < 1e-5 && (y[1] - 1.0).abs() < 0.13);
    }

    /// The entmax-1.5 gradient matches central finite differences of its own forward.
    #[test]
    fn entmax15_gradient_matches_finite_differences() {
        let dev = Device::Cpu;
        let x0 = [3.0f32, 2.2, 1.9, 0.4, -1.0, 2.8];
        let c = [0.7f32, -1.3, 2.1, 0.5, -0.4, 1.1]; // loss = sum(c * p)
        let ct = Tensor::new(&c, &dev).unwrap();
        let xv = Var::new(&x0, &dev).unwrap();
        let loss = (entmax15(xv.as_tensor()).unwrap() * &ct)
            .unwrap()
            .sum_all()
            .unwrap();
        let g: Vec<f32> = loss
            .backward()
            .unwrap()
            .get(&xv)
            .unwrap()
            .to_vec1()
            .unwrap();
        let f = |x: &[f32]| -> f32 {
            let t = Tensor::new(x, &dev).unwrap();
            (entmax15(&t).unwrap() * &ct)
                .unwrap()
                .sum_all()
                .unwrap()
                .to_scalar()
                .unwrap()
        };
        let p: Vec<f32> = entmax15(&Tensor::new(&x0, &dev).unwrap())
            .unwrap()
            .to_vec1()
            .unwrap();
        assert!(
            p.iter().filter(|v| **v == 0.0).count() >= 2,
            "support not sparse: {p:?}"
        );
        let h = 1e-2f32;
        for i in 0..x0.len() {
            let (mut a, mut b) = (x0, x0);
            a[i] += h;
            b[i] -= h;
            let fd = (f(&a) - f(&b)) / (2.0 * h);
            assert!(
                (fd - g[i]).abs() < 2e-3,
                "coord {i}: autograd {} vs fd {fd}",
                g[i]
            );
        }
    }

    /// The training path's index ops all have a backward: gather (router top-k), index_select and
    /// index_add (expert dispatch), and the table lookup with a detached index (piecewise-linear).
    #[test]
    fn routing_and_table_ops_backpropagate() {
        let dev = Device::Cpu;
        let xv = Var::new(&[[0.3f32, -1.2, 2.0, 0.1], [1.5, 0.2, -0.7, 0.9]], &dev).unwrap();
        let x = xv.as_tensor();
        let idx = x
            .detach()
            .arg_sort_last_dim(false)
            .unwrap()
            .narrow(1, 0, 2)
            .unwrap()
            .contiguous()
            .unwrap();
        let top = x.contiguous().unwrap().gather(&idx, 1).unwrap();
        let ti = Tensor::new(&[1u32, 0], &dev).unwrap();
        let rows = top.index_select(&ti, 0).unwrap();
        let out = Tensor::zeros((2, 2), DType::F32, &dev)
            .unwrap()
            .index_add(&ti, &rows, 0)
            .unwrap();
        let sig = Pwl::sigmoid(&dev).unwrap();
        let loss = (sig.silu(&out).unwrap().sum_all().unwrap()
            + entmax15(&top).unwrap().sqr().unwrap().sum_all().unwrap())
        .unwrap();
        let g: Vec<Vec<f32>> = loss
            .backward()
            .unwrap()
            .get(&xv)
            .unwrap()
            .to_vec2()
            .unwrap();
        // Each row's top-2 entries get gradient, the other two get exactly none.
        for (r, row) in g.iter().enumerate() {
            let nz = row.iter().filter(|v| **v != 0.0).count();
            assert_eq!(nz, 2, "row {r}: {row:?}");
            assert!(row.iter().all(|v| v.is_finite()));
        }
    }
}
