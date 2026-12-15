//! Hopf weight code (claude-536): weights coded four at a time on S³ = the Hopf bundle S¹ → S³ → S².
//!
//! Per 128-wide input group of a weight row:
//! 1. Rotate: fixed random signs, then a normalized Walsh–Hadamard transform (adds and subtracts
//!    only; serving applies the same rotation to the activations, since w·x = Rw·Rx).
//! 2. Split into 32 blocks of 4. Each block q = r·u with r = |q| and u = (z1, z2) ∈ S³ ⊂ ℂ².
//! 3. Code u in Hopf coordinates: the base point on S² as height h = |z1|² − |z2|² and longitude
//!    Δ = arg z1 − arg z2, and the fibre phase ψ = arg z1 − Δ/2. For u uniform on S³ (what the
//!    rotation produces), h, Δ and ψ are independent and uniform, so uniform grids on each are
//!    equal-volume cells on S³.
//! 4. Code r / s, with s the group's mean block radius, on per-tensor 1-D Lloyd levels.
//!
//! Bits per weight: (rb + hb + db + fb) / 4, plus one 16-bit scale per 128 weights.

use candle_core::{DType, Result, Tensor};
use std::f32::consts::PI;

pub const G: usize = 128;
const TAU: f32 = 2.0 * PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hopf {
    /// Radius bits.
    pub rb: u8,
    /// Base-point height bits (S²).
    pub hb: u8,
    /// Base-point longitude bits (S²).
    pub db: u8,
    /// Fibre phase bits (S¹).
    pub fb: u8,
}

impl Hopf {
    /// `"rb,hb,db,fb"`, e.g. `"1,2,2,3"`.
    pub fn parse(s: &str) -> Self {
        let v: Vec<u8> = s
            .split(',')
            .map(|x| x.trim().parse().expect("hopf bits"))
            .collect();
        assert_eq!(v.len(), 4, "hopf code is rb,hb,db,fb: {s}");
        Self {
            rb: v[0],
            hb: v[1],
            db: v[2],
            fb: v[3],
        }
    }
    pub fn bits_per_weight(&self) -> f64 {
        (self.rb + self.hb + self.db + self.fb) as f64 / 4.0 + 16.0 / G as f64
    }
    pub fn name(&self) -> String {
        format!("{},{},{},{}", self.rb, self.hb, self.db, self.fb)
    }
}

/// Fixed ±1 signs (splitmix64, seed 536).
fn signs() -> [f32; G] {
    let mut s = [1f32; G];
    let mut x: u64 = 536;
    for v in s.iter_mut() {
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if z & 1 == 1 {
            *v = -1.0;
        }
    }
    s
}

/// Normalized Walsh–Hadamard transform in place; its own inverse.
fn wht(v: &mut [f32]) {
    let n = v.len();
    let mut h = 1;
    while h < n {
        for i in (0..n).step_by(2 * h) {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
        h *= 2;
    }
    let s = 1.0 / (n as f32).sqrt();
    v.iter_mut().for_each(|x| *x *= s);
}

fn wrap(a: f32) -> f32 {
    let w = (a + PI).rem_euclid(TAU) - PI;
    if w >= PI {
        w - TAU
    } else {
        w
    }
}

/// Nearest of `k` uniform phases {0, 2π/k, …}.
fn qphase(a: f32, k: usize) -> f32 {
    let step = TAU / k as f32;
    ((a / step).round().rem_euclid(k as f32)) * step
}

/// Nearest level (levels sorted).
fn nearest(levels: &[f32], x: f32) -> f32 {
    let i = levels.partition_point(|&l| l < x);
    match (i.checked_sub(1).map(|j| levels[j]), levels.get(i)) {
        (Some(a), Some(&b)) => {
            if x - a <= b - x {
                a
            } else {
                b
            }
        }
        (Some(a), None) => a,
        (None, Some(&b)) => b,
        (None, None) => x,
    }
}

/// 1-D Lloyd–Max levels for the samples, `k` levels, from quantile starts.
pub fn lloyd(samples: &[f32], k: usize) -> Vec<f32> {
    let mut s = samples.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let mut lv: Vec<f32> = (0..k).map(|i| s[((2 * i + 1) * n) / (2 * k)]).collect();
    for _ in 0..40 {
        let mut sum = vec![0f64; k];
        let mut cnt = vec![0usize; k];
        for &x in &s {
            let i = lv
                .iter()
                .enumerate()
                .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
                .unwrap()
                .0;
            sum[i] += x as f64;
            cnt[i] += 1;
        }
        for i in 0..k {
            if cnt[i] > 0 {
                lv[i] = (sum[i] / cnt[i] as f64) as f32;
            }
        }
        lv.sort_by(|a, b| a.total_cmp(b));
    }
    lv
}

/// Longitudes per height band: 2^(hb+db) base cells shared in proportion to each band's
/// circumference, so the S² cells are equal-area and roughly square (at least one per band).
pub fn bands(h: Hopf) -> Vec<usize> {
    let kh = 1usize << h.hb;
    let nb = (1usize << (h.hb + h.db)) as f32;
    let w: Vec<f32> = (0..kh)
        .map(|k| {
            let hc = -1.0 + (2 * k + 1) as f32 / kh as f32;
            (1.0 - hc * hc).sqrt()
        })
        .collect();
    let sw: f32 = w.iter().sum();
    w.iter()
        .map(|x| ((nb * x / sw).round() as usize).max(1))
        .collect()
}

/// Code one unit block u ∈ S³ in Hopf coordinates and return the decoded unit vector.
pub fn code_dir(u: [f32; 4], h: Hopf, bands: &[usize]) -> [f32; 4] {
    let [a, b, c, d] = u;
    let ht = (a * a + b * b) - (c * c + d * d);
    let x1 = b.atan2(a);
    let x2 = d.atan2(c);
    let delta = wrap(x1 - x2);
    let psi = x1 - delta / 2.0;
    let kh = 1usize << h.hb;
    let k = (((ht + 1.0) / 2.0 * kh as f32).floor() as isize).clamp(0, kh as isize - 1);
    let hq = -1.0 + (2 * k + 1) as f32 / kh as f32;
    // Δ ∈ [-π, π) on cell centres, never wrapped: a 2π jump in Δ would move both phases by π
    // and decode -u (S³ double-covers the (ψ, Δ) torus).
    let nk = bands[k as usize];
    let ds = TAU / nk as f32;
    let dq = ((delta + PI) / ds).floor().min(nk as f32 - 1.0) * ds + ds / 2.0 - PI;
    let pq = qphase(psi, 1 << h.fb);
    let (m1, m2) = (((1.0 + hq) / 2.0).sqrt(), ((1.0 - hq) / 2.0).sqrt());
    let (y1, y2) = (pq + dq / 2.0, pq - dq / 2.0);
    [m1 * y1.cos(), m1 * y1.sin(), m2 * y2.cos(), m2 * y2.sin()]
}

/// Quantize then decode a row-major `[rows, cols]` weight; `cols % 128 == 0`.
pub fn quantize(w: &[f32], cols: usize, h: Hopf) -> Vec<f32> {
    assert_eq!(cols % G, 0, "input width {cols} is not a multiple of {G}");
    let sg = signs();
    // Rotated groups and their scales.
    let mut rot = w.to_vec();
    let ng = rot.len() / G;
    let mut scale = vec![0f32; ng];
    for (gi, g) in rot.chunks_exact_mut(G).enumerate() {
        g.iter_mut().zip(&sg).for_each(|(x, s)| *x *= s);
        wht(g);
        let m: f32 = g
            .chunks_exact(4)
            .map(|q| q.iter().map(|x| x * x).sum::<f32>().sqrt())
            .sum::<f32>()
            / (G / 4) as f32;
        scale[gi] = m.max(1e-12);
    }
    // Radius levels from a strided sample of r / s.
    let nb = rot.len() / 4;
    let stride = (nb / 65_536).max(1);
    let samp: Vec<f32> = (0..nb)
        .step_by(stride)
        .map(|i| {
            let q = &rot[4 * i..4 * i + 4];
            q.iter().map(|x| x * x).sum::<f32>().sqrt() / scale[4 * i / G]
        })
        .collect();
    let lv = lloyd(&samp, 1 << h.rb);
    let bd = bands(h);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let per = ng.div_ceil(threads);
    std::thread::scope(|sc| {
        for (ci, chunk) in rot.chunks_mut(per * G).enumerate() {
            let (lv, scale, sg, bd) = (&lv, &scale, &sg, &bd);
            sc.spawn(move || {
                for (k, g) in chunk.chunks_exact_mut(G).enumerate() {
                    let s = scale[ci * per + k];
                    for q in g.chunks_exact_mut(4) {
                        let r = q.iter().map(|x| x * x).sum::<f32>().sqrt();
                        let u = if r > 0.0 {
                            [q[0] / r, q[1] / r, q[2] / r, q[3] / r]
                        } else {
                            [1.0, 0.0, 0.0, 0.0]
                        };
                        let rq = s * nearest(lv, r / s);
                        let d = code_dir(u, h, bd);
                        for i in 0..4 {
                            q[i] = rq * d[i];
                        }
                    }
                    wht(g);
                    g.iter_mut().zip(sg).for_each(|(x, s)| *x *= s);
                }
            });
        }
    });
    rot
}

/// The comparison code at the same rotation: each rotated weight rounded on its own, to
/// per-tensor Lloyd levels of w / s, with s the group's RMS (TurboQuant-MSE with a group scale).
pub fn quantize_scalar(w: &[f32], cols: usize, bits: u8) -> Vec<f32> {
    assert_eq!(cols % G, 0, "input width {cols} is not a multiple of {G}");
    let sg = signs();
    let mut rot = w.to_vec();
    let mut scale = Vec::with_capacity(rot.len() / G);
    for g in rot.chunks_exact_mut(G) {
        g.iter_mut().zip(&sg).for_each(|(x, s)| *x *= s);
        wht(g);
        let m = (g.iter().map(|x| x * x).sum::<f32>() / G as f32).sqrt();
        scale.push(m.max(1e-12));
    }
    let stride = (rot.len() / 65_536).max(1);
    let samp: Vec<f32> = (0..rot.len())
        .step_by(stride)
        .map(|i| rot[i] / scale[i / G])
        .collect();
    let lv = lloyd(&samp, 1 << bits);
    for (g, s) in rot.chunks_exact_mut(G).zip(&scale) {
        g.iter_mut().for_each(|x| *x = s * nearest(&lv, *x / s));
        wht(g);
        g.iter_mut().zip(&sg).for_each(|(x, s)| *x *= s);
    }
    rot
}

/// A weight code: Hopf blocks of four, or rotated scalar rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WCode {
    Hopf(Hopf),
    Scalar(u8),
}

impl WCode {
    /// `hopf:rb,hb,db,fb` or `scalar:bits`.
    pub fn parse(s: &str) -> Self {
        match s.split_once(':') {
            Some(("hopf", b)) => WCode::Hopf(Hopf::parse(b)),
            Some(("scalar", b)) => WCode::Scalar(b.parse().expect("scalar bits")),
            _ => panic!("weight code is hopf:rb,hb,db,fb or scalar:bits, not {s}"),
        }
    }
    pub fn bits_per_weight(&self) -> f64 {
        match self {
            WCode::Hopf(h) => h.bits_per_weight(),
            WCode::Scalar(b) => *b as f64 + 16.0 / G as f64,
        }
    }
    pub fn name(&self) -> String {
        match self {
            WCode::Hopf(h) => format!("hopf:{}", h.name()),
            WCode::Scalar(b) => format!("scalar:{b}"),
        }
    }
    /// Code then decode a `[rows, cols]` tensor, returned on the same device.
    pub fn apply(&self, w: &Tensor) -> Result<Tensor> {
        let (o, i) = w.dims2()?;
        let v: Vec<f32> = w.to_dtype(DType::F32)?.flatten_all()?.to_vec1()?;
        let q = match self {
            WCode::Hopf(h) => quantize(&v, i, *h),
            WCode::Scalar(b) => quantize_scalar(&v, i, *b),
        };
        Tensor::from_vec(q, (o, i), w.device())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gauss(n: usize, seed: u64) -> Vec<f32> {
        let mut x = seed;
        let mut u = || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((x >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        };
        (0..n)
            .map(|_| ((-2.0 * u().ln()).sqrt() * (TAU as f64 * u()).cos()) as f32)
            .collect()
    }

    fn rel_mse(a: &[f32], b: &[f32]) -> f64 {
        let n: f64 = a.iter().zip(b).map(|(x, y)| ((x - y) as f64).powi(2)).sum();
        let d: f64 = a.iter().map(|x| (*x as f64).powi(2)).sum();
        n / d
    }

    /// The comparison code reproduces Lloyd–Max on Gaussian data: 0.1175 / 0.0345 / 0.0095 at
    /// 2 / 3 / 4 bits (Max 1960).
    #[test]
    fn scalar_code_matches_lloyd_max() {
        let w = gauss(256 * 512, 4);
        for (b, d) in [(2u8, 0.1175), (3, 0.0345), (4, 0.0095)] {
            let e = rel_mse(&w, &quantize_scalar(&w, 512, b));
            eprintln!("scalar {b}: rel mse {e:.4} (Lloyd–Max {d})");
            assert!((e - d).abs() < 0.15 * d, "{b} bits: {e} vs {d}");
        }
    }

    #[test]
    fn rotation_is_orthogonal_and_self_inverse() {
        let v = gauss(G, 1);
        let mut w = v.clone();
        wht(&mut w);
        let n0: f32 = v.iter().map(|x| x * x).sum();
        let n1: f32 = w.iter().map(|x| x * x).sum();
        assert!((n0 - n1).abs() / n0 < 1e-5);
        wht(&mut w);
        assert!(v.iter().zip(&w).all(|(a, b)| (a - b).abs() < 1e-5));
    }

    #[test]
    fn hopf_coordinates_round_trip_at_high_resolution() {
        let h = Hopf::parse("0,12,12,12");
        for q in gauss(4000, 2).chunks_exact(4) {
            let r = q.iter().map(|x| x * x).sum::<f32>().sqrt();
            let u = [q[0] / r, q[1] / r, q[2] / r, q[3] / r];
            let d = code_dir(u, h, &bands(h));
            let e: f32 = u.iter().zip(&d).map(|(a, b)| (a - b).powi(2)).sum();
            assert!(e < 1e-4, "{u:?} -> {d:?}");
        }
    }

    /// Prints the Hopf code's relative MSE on Gaussian rows next to TurboQuant's scalar
    /// Lloyd–Max distortion at the same bits (0.117 / 0.03 / 0.009 at 2 / 3 / 4 b), and asserts
    /// the error falls as bits are added.
    #[test]
    fn hopf_error_falls_with_bits() {
        let w = gauss(256 * 512, 3);
        let mut last = f64::MAX;
        for s in ["1,2,2,3", "2,3,3,4", "2,4,5,5"] {
            let h = Hopf::parse(s);
            let e = rel_mse(&w, &quantize(&w, 512, h));
            eprintln!("hopf {s}: {:.3} b/w, rel mse {e:.4}", h.bits_per_weight());
            assert!(e < last, "{s}: {e} not below {last}");
            last = e;
        }
    }
}

#[cfg(test)]
mod sweep {
    use super::*;
    /// `cargo test --release --lib sweep -- --ignored --nocapture`: best split per total bits.
    #[test]
    #[ignore]
    fn allocation_sweep() {
        let mut x: u64 = 9;
        let mut u = || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((x >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        };
        let w: Vec<f32> = (0..128 * 512)
            .map(|_| ((-2.0 * u().ln()).sqrt() * (std::f64::consts::TAU * u()).cos()) as f32)
            .collect();
        let d: f64 = w.iter().map(|x| (*x as f64).powi(2)).sum();
        for tot in [8u8, 10, 12, 16] {
            let mut best = (f64::MAX, String::new());
            for rb in 0..=4u8 {
                for hb in 0..=tot {
                    for db in 0..=tot {
                        if rb + hb + db > tot {
                            continue;
                        }
                        let h = Hopf {
                            rb,
                            hb,
                            db,
                            fb: tot - rb - hb - db,
                        };
                        let q = quantize(&w, 512, h);
                        let n: f64 = w
                            .iter()
                            .zip(&q)
                            .map(|(a, b)| ((a - b) as f64).powi(2))
                            .sum();
                        if n / d < best.0 {
                            best = (n / d, h.name());
                        }
                    }
                }
            }
            let hb = Hopf::parse(&best.1);
            let cells: usize = bands(hb).iter().sum();
            eprintln!(
                "total {tot} bits ({} b/w): best {} rel mse {:.4}, base cells {} of {}",
                tot as f64 / 4.0,
                best.1,
                best.0,
                cells,
                1usize << (hb.hb + hb.db)
            );
        }
    }
}
