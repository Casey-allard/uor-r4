//! Float checkpoint to the integer `UORTRN01` file that `crates/uor-r4-ternary-serve` runs, plus the
//! float side of the comparison between the two. Training-side code: the served crate holds no float.

use crate::model::mlp_inter;
use candle_core::{Device, Tensor};
use std::collections::HashMap;
use std::io::Write;

type Res<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn vec_of(map: &HashMap<String, Tensor>, name: &str) -> Res<Vec<f32>> {
    let t = map.get(name).ok_or_else(|| format!("checkpoint has no tensor {name}"))?;
    Ok(t.to_dtype(candle_core::DType::F32)?.flatten_all()?.to_vec1::<f32>()?)
}

fn q16(v: f32) -> i32 {
    (f64::from(v) * 65536.0).round() as i32
}

fn put_q16(out: &mut Vec<u8>, v: &[f32]) {
    for &x in v {
        out.extend(q16(x).to_le_bytes());
    }
}

/// One ternary layer: input-norm weight, weight scale `mean |w|` in Q32, then the `+1` and `-1` masks.
/// The ternary value is `clamp(round(w / mean |w|), -1, 1)`, as `model::weight_quant`.
fn put_ternary(out: &mut Vec<u8>, map: &HashMap<String, Tensor>, name: &str, n_in: usize, n_out: usize, counts: &mut [u64; 3]) -> Res<()> {
    let w = vec_of(map, &format!("{name}.weight"))?;
    if w.len() != n_in * n_out {
        return Err(format!("{name}.weight has {} values, expected {}", w.len(), n_in * n_out).into());
    }
    put_q16(out, &vec_of(map, &format!("{name}.norm.weight"))?);
    let mean = (w.iter().map(|v| f64::from(v.abs())).sum::<f64>() / w.len() as f64) as f32;
    let scale = 1.0f32 / mean.max(1e-5);
    out.extend(((f64::from(1.0 / scale) * 4_294_967_296.0).round() as u64).to_le_bytes());
    let words = n_in.div_ceil(64);
    let (mut pos, mut neg) = (vec![0u64; n_out * words], vec![0u64; n_out * words]);
    for r in 0..n_out {
        for j in 0..n_in {
            let t = (w[r * n_in + j] * scale).round().clamp(-1.0, 1.0);
            if t > 0.5 {
                pos[r * words + j / 64] |= 1 << (j % 64);
                counts[2] += 1;
            } else if t < -0.5 {
                neg[r * words + j / 64] |= 1 << (j % 64);
                counts[0] += 1;
            } else {
                counts[1] += 1;
            }
        }
    }
    for v in pos.iter().chain(&neg) {
        out.extend(v.to_le_bytes());
    }
    Ok(())
}

/// `export --ckpt model.safetensors --vocab V --d D --layers L --out model.uortrn`
/// With `read = Some((gain, shift))` the file is `UORTRN02` and carries the causal read of every layer.
pub fn export(ckpt: &str, vocab: usize, d: usize, layers: usize, read: Option<(f64, bool)>, out_path: &str) -> Res<()> {
    let map = candle_core::safetensors::load(ckpt, &Device::Cpu)?;
    let inter = mlp_inter(d);
    let mut out: Vec<u8> = Vec::new();
    out.extend(if read.is_some() { b"UORTRN02" } else { b"UORTRN01" });
    for v in [vocab, d, layers, inter] {
        out.extend((v as u32).to_le_bytes());
    }
    if let Some((gain, shift)) = read {
        out.extend((1u32 | if shift { 2 } else { 0 }).to_le_bytes());
        out.extend((((gain / (d as f64).sqrt()) * 4_294_967_296.0).round() as u64).to_le_bytes());
    }
    put_q16(&mut out, &vec_of(&map, "embeddings.weight")?);
    // Lower bounds as the model computes them: p^2 / sum over layers, cumulative sum minus the first row.
    let p = vec_of(&map, "lower_bounds")?;
    let mut lb = vec![0f32; layers * d];
    for j in 0..d {
        let tot: f32 = (0..layers).map(|l| p[l * d + j] * p[l * d + j]).sum();
        let first = p[j] * p[j] / tot;
        let mut acc = 0f32;
        for l in 0..layers {
            acc += p[l * d + j] * p[l * d + j] / tot;
            lb[l * d + j] = acc - first;
        }
    }
    let mut counts = [0u64; 3];
    for l in 0..layers {
        let pre = format!("layers.{l}");
        put_q16(&mut out, &lb[l * d..(l + 1) * d]);
        put_q16(&mut out, &vec_of(&map, &format!("{pre}.attn_norm.weight"))?);
        for k in ["i_proj", "f_proj", "g_proj", "o_proj"] {
            put_ternary(&mut out, &map, &format!("{pre}.attn.{k}"), d, d, &mut counts)?;
        }
        put_q16(&mut out, &vec_of(&map, &format!("{pre}.attn.g_norm.weight"))?);
        if read.is_some() {
            put_q16(&mut out, &vec_of(&map, &format!("{pre}.read.norm.weight"))?);
            for k in ["q_proj", "k_proj", "v_proj", "o_proj"] {
                put_ternary(&mut out, &map, &format!("{pre}.read.{k}"), d, d, &mut counts)?;
            }
        }
        put_q16(&mut out, &vec_of(&map, &format!("{pre}.mlp_norm.weight"))?);
        put_ternary(&mut out, &map, &format!("{pre}.mlp.gate_proj"), d, 2 * inter, &mut counts)?;
        put_ternary(&mut out, &map, &format!("{pre}.mlp.down_proj"), inter, d, &mut counts)?;
    }
    put_q16(&mut out, &vec_of(&map, "norm.weight")?);
    put_ternary(&mut out, &map, "lm_head", d, vocab, &mut counts)?;
    std::fs::File::create(out_path)?.write_all(&out)?;
    println!("{}", serde_json::json!({"event": "export", "out": out_path, "bytes": out.len(), "vocab": vocab, "d": d, "layers": layers,
        "inter": inter, "ternary_minus": counts[0], "ternary_zero": counts[1], "ternary_plus": counts[2]}));
    Ok(())
}

/// `compare --float F.f32 --int I.i64 --vocab V`: float logits (f32 LE) against the integer server's
/// Q16 scores (i64 LE) for the same positions.
pub fn compare(float_path: &str, int_path: &str, vocab: usize) -> Res<()> {
    let f: Vec<f32> = std::fs::read(float_path)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let i: Vec<f64> = std::fs::read(int_path)?
        .chunks_exact(8)
        .map(|c| i64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]) as f64 / 65536.0)
        .collect();
    let n = f.len().min(i.len()) / vocab;
    if n == 0 {
        return Err("no whole position to compare".into());
    }
    let (mut max_abs, mut sum_abs, mut same_top, mut max_f) = (0f64, 0f64, 0usize, 0f64);
    for p in 0..n {
        let (a, b) = (&f[p * vocab..(p + 1) * vocab], &i[p * vocab..(p + 1) * vocab]);
        let top = |v: &mut dyn Iterator<Item = f64>| v.enumerate().fold((0usize, f64::MIN), |m, (k, x)| if x > m.1 { (k, x) } else { m }).0;
        if top(&mut a.iter().map(|&x| f64::from(x))) == top(&mut b.iter().copied()) {
            same_top += 1;
        }
        for (x, y) in a.iter().zip(b) {
            let e = (f64::from(*x) - y).abs();
            max_abs = max_abs.max(e);
            sum_abs += e;
            max_f = max_f.max(f64::from(x.abs()));
        }
    }
    println!("{}", serde_json::json!({"event": "compare", "positions": n, "float_positions": f.len() / vocab, "int_positions": i.len() / vocab,
        "same_top1": same_top, "max_abs_diff": max_abs, "mean_abs_diff": sum_abs / (n * vocab) as f64, "max_abs_float_logit": max_f}));
    Ok(())
}
