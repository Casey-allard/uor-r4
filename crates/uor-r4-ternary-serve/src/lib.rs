//! Integer server for a ternary MatMul-free LM trained in float (D97, CHARTER 3.14).
//!
//! The model is the one the D97 training-only crate trains (arXiv 2406.02528 with the project's rational
//! gates). Here every value is a Q16 fixed-point integer held in an `i64`. A ternary layer never
//! multiplies a weight by an activation: the 8-bit activations are split into eight bit planes, each
//! output row keeps a mask of its `+1` weights and a mask of its `-1` weights, and the row sum is
//! `sum_b 2^b (popcount(pos & plane_b) - popcount(neg & plane_b))` with a per-row offset. There is no
//! float, no exponential and no dense matrix product in this crate.
//!
//! File format `UORTRN01` (little-endian): magic, then u32 vocab, d, layers, inter; the embedding table
//! (i32 Q16); per layer the lower bound (i32 Q16, zeros for layer 0), `attn_norm`, the four mixer
//! layers `i f g o`, `g_norm`, `mlp_norm`, `gate_proj`, `down_proj`; then `norm` and `lm_head`. A norm
//! is its weight (i32 Q16). A ternary layer is its input-norm weight (i32 Q16), its weight scale
//! (i64 Q32), and its `+1` and `-1` masks (u64 words, row by row).

#![forbid(unsafe_code)]

pub const MAGIC: &[u8; 8] = b"UORTRN01";
/// `UORTRN02`: as `UORTRN01`, plus after `inter` a u32 flags word (bit 0: every layer has a causal in-context read;
/// bit 1: the read's key comes from the previous position), a u64 Q32 score multiplier (`gain / sqrt(d)`), and per
/// layer, after `g_norm`, the read: `read_norm` (i32 Q16) then the ternary layers `q k v o`.
pub const MAGIC2: &[u8; 8] = b"UORTRN02";
pub const ONE: i64 = 1 << 16;
/// `1e-6` and `1e-8` in Q32, the two norm epsilons of the trained model.
pub const EPS_BLOCK_Q32: i128 = 4295;
pub const EPS_LAYER_Q32: i128 = 43;

fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// `x / sqrt(mean(x^2) + eps) * w`, all Q16.
pub fn rms_norm(x: &[i64], w: &[i32], eps_q32: i128, out: &mut [i64]) {
    let ss: i128 = x.iter().map(|&v| i128::from(v) * i128::from(v)).sum();
    let ms = ss / x.len() as i128 + eps_q32;
    let rms = (isqrt(ms as u128) as i64).max(1);
    for ((o, &v), &g) in out.iter_mut().zip(x).zip(w) {
        let q = (i128::from(v) << 20) / i128::from(rms);
        *o = ((q * i128::from(g) + (1 << 19)) >> 20) as i64;
    }
}

/// `z^2 / (1 + z^2)` in Q16.
pub fn rgate(z: i64) -> i64 {
    let z2 = i128::from(z) * i128::from(z);
    ((z2 << 16) / (z2 + (1i128 << 32))) as i64
}

/// `x * rgate(x)` in Q16.
pub fn rswish(x: i64) -> i64 {
    ((i128::from(x) * i128::from(rgate(x)) + (1 << 15)) >> 16) as i64
}

/// Threads a ternary layer may split its rows over (1 = none). Set once by the binary.
pub static THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

pub struct Ternary {
    pub n_in: usize,
    pub n_out: usize,
    words: usize,
    norm_w: Vec<i32>,
    scale_q32: i64,
    pos: Vec<u64>,
    neg: Vec<u64>,
    /// `128 * (count(+1) - count(-1))` per row: the activations enter the planes offset by 128.
    offset: Vec<i64>,
}

impl Ternary {
    /// `out = W_ternary * quant8(norm(x)) * scale`, Q16 in and out. `scratch` holds the normed input.
    pub fn forward(&self, x: &[i64], scratch: &mut Vec<i64>, out: &mut [i64]) {
        scratch.resize(self.n_in, 0);
        rms_norm(x, &self.norm_w, EPS_LAYER_Q32, scratch);
        let m = scratch.iter().map(|v| v.abs()).max().unwrap_or(0).max(1);
        let mut planes = vec![0u64; 8 * self.words];
        for (j, &v) in scratch.iter().enumerate() {
            // Round half away from zero, as the trainer's `round`; the largest entry maps to 127.
            let n = v * 127;
            let a = if n >= 0 { (2 * n + m) / (2 * m) } else { -((-2 * n + m) / (2 * m)) }.clamp(-128, 127);
            let u = (a + 128) as u64;
            for b in 0..8 {
                planes[b * self.words + j / 64] |= ((u >> b) & 1) << (j % 64);
            }
        }
        let k = i128::from(m) * i128::from(self.scale_q32);
        let threads = THREADS.load(std::sync::atomic::Ordering::Relaxed).max(1);
        if threads > 1 && self.n_out >= 2 * threads {
            // Rows are independent, so any split gives the same integers as the single-thread loop.
            let per = self.n_out.div_ceil(threads);
            let planes = &planes;
            std::thread::scope(|sc| {
                for (c, chunk) in out.chunks_mut(per).enumerate() {
                    sc.spawn(move || self.rows(c * per, planes, k, chunk));
                }
            });
        } else {
            self.rows(0, &planes, k, out);
        }
    }

    /// Rows `first..first + out.len()` of the product against the eight activation bit planes.
    fn rows(&self, first: usize, planes: &[u64], k: i128, out: &mut [i64]) {
        for (i, o) in out.iter_mut().enumerate() {
            let r = first + i;
            let (p, n) = (&self.pos[r * self.words..(r + 1) * self.words], &self.neg[r * self.words..(r + 1) * self.words]);
            let mut s = 0i64;
            for b in 0..8 {
                let pl = &planes[b * self.words..(b + 1) * self.words];
                let mut c = 0i64;
                for w in 0..self.words {
                    c += i64::from((p[w] & pl[w]).count_ones()) - i64::from((n[w] & pl[w]).count_ones());
                }
                s += c << b;
            }
            s -= self.offset[r];
            *o = ((i128::from(s) * k / 127) >> 32) as i64;
        }
    }
}

/// Causal in-context read: `w_ij = relu(s_ij)^2 / (eps + sum_j relu(s_ij)^2)` over `j <= i`; the output is
/// `o(sum_j w_ij v_j)`. No exponential, one division per position.
struct ReadLayer {
    norm: Vec<i32>,
    q: Ternary,
    k: Ternary,
    v: Ternary,
    o: Ternary,
}

struct Layer {
    lb: Option<Vec<i32>>,
    attn_norm: Vec<i32>,
    i_proj: Ternary,
    f_proj: Ternary,
    g_proj: Ternary,
    o_proj: Ternary,
    g_norm: Vec<i32>,
    read: Option<ReadLayer>,
    mlp_norm: Vec<i32>,
    gate_proj: Ternary,
    down_proj: Ternary,
}

pub struct Model {
    pub vocab: usize,
    pub d: usize,
    pub inter: usize,
    emb: Vec<i32>,
    layers: Vec<Layer>,
    norm: Vec<i32>,
    head: Ternary,
    /// `(score multiplier in Q32, key from the previous position)` when the layers carry a read.
    read: Option<(i64, bool)>,
}

/// The state: one Q16 recurrent vector of width `d` per layer; with a read also, per layer, the previous
/// position's normed input and every earlier position's key and value.
pub struct State {
    h: Vec<Vec<i64>>,
    prev: Vec<Vec<i64>>,
    kv: Vec<Vec<(Vec<i64>, Vec<i64>)>>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("model file is truncated".to_owned());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u32(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| "u32")?) as usize)
    }
    fn i32s(&mut self, n: usize) -> Result<Vec<i32>, String> {
        Ok(self.take(4 * n)?.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
    }
    fn u64s(&mut self, n: usize) -> Result<Vec<u64>, String> {
        Ok(self.take(8 * n)?.chunks_exact(8).map(|c| u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect())
    }
    fn ternary(&mut self, n_in: usize, n_out: usize) -> Result<Ternary, String> {
        let words = n_in.div_ceil(64);
        let norm_w = self.i32s(n_in)?;
        let scale_q32 = i64::try_from(self.u64s(1)?[0]).ok().filter(|&s| s <= 1 << 40).ok_or("a weight scale is out of range")?;
        let pos = self.u64s(n_out * words)?;
        let neg = self.u64s(n_out * words)?;
        let mut offset = Vec::with_capacity(n_out);
        for r in 0..n_out {
            let (p, n) = (&pos[r * words..(r + 1) * words], &neg[r * words..(r + 1) * words]);
            if p.iter().zip(n).any(|(a, b)| a & b != 0) {
                return Err("a weight is marked +1 and -1".to_owned());
            }
            let stray = if n_in % 64 == 0 { 0 } else { !0u64 << (n_in % 64) };
            if (p[words - 1] | n[words - 1]) & stray != 0 {
                return Err("a weight mask has bits past the row's inputs".to_owned());
            }
            let cnt = |m: &[u64]| m.iter().map(|w| i64::from(w.count_ones())).sum::<i64>();
            offset.push(128 * (cnt(p) - cnt(n)));
        }
        Ok(Ternary { n_in, n_out, words, norm_w, scale_q32, pos, neg, offset })
    }
}

impl Model {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let magic = r.take(8)?;
        if magic != MAGIC && magic != MAGIC2 {
            return Err("not a UORTRN01 or UORTRN02 file".to_owned());
        }
        let (vocab, d, n_layers, inter) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let mut read = None;
        if magic == MAGIC2 {
            let flags = r.u32()?;
            let scale = i64::try_from(r.u64s(1)?[0]).ok().filter(|&s| s <= 1 << 40).ok_or("the read's score multiplier is out of range")?;
            if flags > 3 {
                return Err("unknown flag bits".to_owned());
            }
            if flags & 1 != 0 {
                read = Some((scale, flags & 2 != 0));
            }
        }
        if vocab == 0 || d == 0 || inter == 0 || vocab > 1 << 20 || d > 1 << 16 || inter > 1 << 18 || n_layers > 1 << 10 {
            return Err("header sizes out of range".to_owned());
        }
        let emb = r.i32s(vocab * d)?;
        let mut layers = Vec::with_capacity(n_layers);
        for l in 0..n_layers {
            let lb = r.i32s(d)?;
            layers.push(Layer {
                lb: (l > 0).then_some(lb),
                attn_norm: r.i32s(d)?,
                i_proj: r.ternary(d, d)?,
                f_proj: r.ternary(d, d)?,
                g_proj: r.ternary(d, d)?,
                o_proj: r.ternary(d, d)?,
                g_norm: r.i32s(d)?,
                read: if read.is_some() {
                    Some(ReadLayer { norm: r.i32s(d)?, q: r.ternary(d, d)?, k: r.ternary(d, d)?, v: r.ternary(d, d)?, o: r.ternary(d, d)? })
                } else {
                    None
                },
                mlp_norm: r.i32s(d)?,
                gate_proj: r.ternary(d, 2 * inter)?,
                down_proj: r.ternary(inter, d)?,
            });
        }
        let norm = r.i32s(d)?;
        let head = r.ternary(d, vocab)?;
        if !r.0.is_empty() {
            return Err("model file has trailing bytes".to_owned());
        }
        Ok(Self { vocab, d, inter, emb, layers, norm, head, read })
    }

    pub fn new_state(&self) -> State {
        let n = self.layers.len();
        State { h: vec![vec![0i64; self.d]; n], prev: vec![vec![0i64; self.d]; n], kv: vec![Vec::new(); n] }
    }

    /// Feed one token; `logits` (Q16, length `vocab`) receives the scores for the next token.
    pub fn step(&self, token: u32, st: &mut State, logits: &mut [i64]) -> Result<(), String> {
        let (d, t) = (self.d, token as usize);
        if t >= self.vocab || logits.len() != self.vocab {
            return Err("token id or logits length out of range".to_owned());
        }
        let mut h: Vec<i64> = self.emb[t * d..(t + 1) * d].iter().map(|&v| i64::from(v)).collect();
        let mut scratch = Vec::new();
        let (mut x, mut a, mut b, mut c) = (vec![0i64; d], vec![0i64; d], vec![0i64; d], vec![0i64; d]);
        let mut gy = vec![0i64; 2 * self.inter];
        let mut z = vec![0i64; self.inter];
        for (li, (layer, hs)) in self.layers.iter().zip(st.h.iter_mut()).enumerate() {
            rms_norm(&h, &layer.attn_norm, EPS_BLOCK_Q32, &mut x);
            layer.i_proj.forward(&x, &mut scratch, &mut a);
            layer.f_proj.forward(&x, &mut scratch, &mut b);
            layer.g_proj.forward(&x, &mut scratch, &mut c);
            for j in 0..d {
                let mut f = rgate(b[j]);
                if let Some(lb) = &layer.lb {
                    let lo = i64::from(lb[j]);
                    f = lo + (((ONE - lo) * f) >> 16);
                }
                let i = (rswish(a[j]) * (ONE - f)) >> 16;
                hs[j] = ((f * hs[j]) >> 16) + i;
            }
            rms_norm(&c, &layer.g_norm, EPS_BLOCK_Q32, &mut a);
            for j in 0..d {
                b[j] = (a[j] * rswish(hs[j])) >> 16;
            }
            layer.o_proj.forward(&b, &mut scratch, &mut c);
            for j in 0..d {
                h[j] += c[j];
            }
            if let (Some(rd), Some((scale, shift))) = (&layer.read, self.read) {
                rms_norm(&h, &rd.norm, EPS_BLOCK_Q32, &mut x);
                let (mut q, mut k, mut v) = (vec![0i64; d], vec![0i64; d], vec![0i64; d]);
                rd.q.forward(&x, &mut scratch, &mut q);
                rd.v.forward(&x, &mut scratch, &mut v);
                rd.k.forward(if shift { &st.prev[li] } else { &x }, &mut scratch, &mut k);
                st.prev[li].clone_from(&x);
                st.kv[li].push((k, v));
                // Scores in Q16: (q . k) is Q32, times the Q32 multiplier is Q64, shifted down to Q16.
                let mut w2: Vec<i128> = Vec::with_capacity(st.kv[li].len());
                for (kj, _) in &st.kv[li] {
                    let dot: i128 = q.iter().zip(kj).map(|(&a, &b)| i128::from(a) * i128::from(b)).sum();
                    let s = (dot * i128::from(scale)) >> 48;
                    w2.push(if s > 0 { s * s } else { 0 });
                }
                let den: i128 = w2.iter().sum::<i128>() + EPS_BLOCK_Q32;
                for j in 0..d {
                    let num: i128 = w2.iter().zip(&st.kv[li]).map(|(&w, (_, vj))| w * i128::from(vj[j])).sum();
                    b[j] = (num / den) as i64;
                }
                rd.o.forward(&b, &mut scratch, &mut c);
                for j in 0..d {
                    h[j] += c[j];
                }
            }
            rms_norm(&h, &layer.mlp_norm, EPS_BLOCK_Q32, &mut x);
            layer.gate_proj.forward(&x, &mut scratch, &mut gy);
            for j in 0..self.inter {
                z[j] = (rswish(gy[j]) * gy[self.inter + j]) >> 16;
            }
            layer.down_proj.forward(&z, &mut scratch, &mut c);
            for j in 0..d {
                h[j] += c[j];
            }
        }
        rms_norm(&h, &self.norm, EPS_BLOCK_Q32, &mut x);
        self.head.forward(&x, &mut scratch, logits);
        Ok(())
    }
}

/// Greedy decode over ids `1..vocab` (id 0 is BOS, id 1 ends the reply); with `norep3` an id that
/// would complete an already written trigram is skipped. Ties go to the lower id. Returns the new ids
/// and why it stopped (`eos`, `cap` or `no_candidate`).
pub fn decode(m: &Model, prefix: &[u32], cap: usize, norep3: bool) -> Result<(Vec<u32>, &'static str), String> {
    decode_with(m, prefix, cap, norep3, 1, Some(0))
}

/// `decode` for another vocabulary layout: `eos` ends the reply and `never`, if given, is an id that is
/// never written (a BOS). With `never` absent every id is a candidate, as in a vocabulary whose only
/// special id is its end token.
pub fn decode_with(m: &Model, prefix: &[u32], cap: usize, norep3: bool, eos: u32, never: Option<u32>) -> Result<(Vec<u32>, &'static str), String> {
    let mut st = m.new_state();
    let mut z = vec![0i64; m.vocab];
    for &t in prefix {
        m.step(t, &mut st, &mut z)?;
    }
    let mut out: Vec<u32> = Vec::new();
    for _ in 0..cap {
        let n = out.len();
        let banned = |t: u32| norep3 && n >= 2 && out.windows(3).any(|w| w[0] == out[n - 2] && w[1] == out[n - 1] && w[2] == t);
        let mut best: Option<u32> = None;
        for t in 0..m.vocab as u32 {
            if Some(t) != never && !banned(t) && best.map_or(true, |b| z[t as usize] > z[b as usize]) {
                best = Some(t);
            }
        }
        let Some(next) = best else {
            return Ok((out, "no_candidate"));
        };
        if next == eos {
            return Ok((out, "eos"));
        }
        out.push(next);
        m.step(next, &mut st, &mut z)?;
    }
    Ok((out, "cap"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_is_floor_sqrt() {
        for n in [0u128, 1, 2, 3, 4, 15, 16, 17, 1 << 40, (1 << 40) + 1, u128::from(u64::MAX)] {
            let r = isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "{n}");
        }
    }

    #[test]
    fn gate_is_between_zero_and_one_and_even() {
        for z in [-10 * ONE, -ONE, -1, 0, 1, ONE / 2, ONE, 300 * ONE] {
            let g = rgate(z);
            assert!((0..ONE).contains(&g));
            assert_eq!(g, rgate(-z));
        }
        assert_eq!(rgate(ONE), ONE / 2);
    }

    /// A ternary layer through bit planes equals the plain signed sum over the quantized activations.
    #[test]
    fn plane_sum_equals_signed_sum() {
        let (n_in, n_out) = (130usize, 7usize);
        let words = n_in.div_ceil(64);
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut bytes = Vec::new();
        let mut w = vec![0i8; n_in * n_out];
        for _ in 0..n_in {
            bytes.extend((ONE as i32).to_le_bytes());
        }
        bytes.extend((1u64 << 32).to_le_bytes());
        let (mut pos, mut neg) = (vec![0u64; n_out * words], vec![0u64; n_out * words]);
        for r in 0..n_out {
            for j in 0..n_in {
                let t = (rnd() % 3) as i8 - 1;
                w[r * n_in + j] = t;
                if t == 1 {
                    pos[r * words + j / 64] |= 1 << (j % 64);
                } else if t == -1 {
                    neg[r * words + j / 64] |= 1 << (j % 64);
                }
            }
        }
        for v in pos.iter().chain(&neg) {
            bytes.extend(v.to_le_bytes());
        }
        let layer = Reader(&bytes).ternary(n_in, n_out).unwrap();
        let x: Vec<i64> = (0..n_in).map(|_| (rnd() % (8 * ONE as u64)) as i64 - 4 * ONE).collect();
        let (mut scratch, mut out) = (Vec::new(), vec![0i64; n_out]);
        layer.forward(&x, &mut scratch, &mut out);
        let m = scratch.iter().map(|v| v.abs()).max().unwrap();
        for r in 0..n_out {
            let mut s = 0i64;
            for j in 0..n_in {
                let n = scratch[j] * 127;
                let a = if n >= 0 { (2 * n + m) / (2 * m) } else { -((-2 * n + m) / (2 * m)) };
                s += i64::from(w[r * n_in + j]) * a;
            }
            assert_eq!(out[r], ((i128::from(s) * i128::from(m) * (1i128 << 32) / 127) >> 32) as i64);
        }
    }
}
