//! claude-536 stage 0.
//!
//! `stage0 ppl --model DIR --tokenizer FILE --eval a.txt [--len 512 --eval-seqs 8]`
//!   Reference check: all 40 layers of the bf16-weight reference, mean next-token cross-entropy.
//!
//! `stage0 g0 --model DIR --tokenizer FILE --train a.txt,b.txt --eval c.txt --layers 2,3
//!     [--len 512 --train-seqs 48 --val-seqs 4 --eval-seqs 8 --steps 400 --lr 1e-4 --out g0.json]`
//!   Runs the reference to each target layer on real text, then per target layer: the
//!   replacement attribution (untrained), local distillation of the fully converted block, and G0:
//!   ||d_conv - d_ref|| / ||d_ref|| <= 0.05 on the eval book, d = block output - block input.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use candle_core::{Device, Result, Tensor, D};
use candle_nn::{AdamW, Optimizer, ParamsAdamW};
use serde_json::json;
use tokenizers::Tokenizer;
use uor_r4_moe_convert::block::{final_norm, Block, Repl, Store, LAYERS};
use uor_r4_moe_convert::hopf::WCode;

const G0_BAR: f64 = 0.05;
const PPL_BAR: f64 = 3.0;

fn arg<'a>(m: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    m.get(k).map(|s| s.as_str()).unwrap_or(d)
}

fn num<T: std::str::FromStr>(m: &HashMap<String, String>, k: &str, d: &str) -> T {
    arg(m, k, d)
        .parse()
        .unwrap_or_else(|_| panic!("--{k} must be a number"))
}

/// Non-overlapping windows of `len` tokens; the first two windows of each book (the Gutenberg
/// header) are skipped.
fn windows(tok: &Tokenizer, files: &str, len: usize, n: usize) -> Vec<Vec<u32>> {
    let mut out = Vec::new();
    for f in files.split(',').filter(|s| !s.is_empty()) {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        let ids = tok
            .encode(text, false)
            .expect("tokenize")
            .get_ids()
            .to_vec();
        for w in ids.chunks_exact(len).skip(2) {
            if out.len() == n {
                return out;
            }
            out.push(w.to_vec());
        }
    }
    assert_eq!(out.len(), n, "{files}: only {} windows of {len}", out.len());
    out
}

fn embed(store: &Store, seqs: &[Vec<u32>]) -> Result<Vec<Tensor>> {
    let e = store.embed()?;
    seqs.iter()
        .map(|s| e.index_select(&Tensor::new(s.as_slice(), &store.dev)?, 0))
        .collect()
}

/// sqrt( sum ||d_b - d_ref||^2 / sum ||d_ref||^2 ) over the pairs.
fn rel(b: &Block, pairs: &[(Tensor, Tensor)]) -> Result<f64> {
    let (mut num, mut den) = (0f64, 0f64);
    for (x, y) in pairs {
        let dr = (y - x)?;
        let dc = (b.forward(x)? - x)?;
        num += (dc - &dr)?.sqr()?.sum_all()?.to_scalar::<f32>()? as f64;
        den += dr.sqr()?.sum_all()?.to_scalar::<f32>()? as f64;
    }
    Ok((num / den).sqrt())
}

fn ppl(m: &HashMap<String, String>, store: &Store, tok: &Tokenizer) -> Result<serde_json::Value> {
    let len: usize = num(m, "len", "512");
    let seqs = windows(tok, arg(m, "eval", ""), len, num(m, "eval-seqs", "8"));
    let mut hs = embed(store, &seqs)?;
    for l in 0..LAYERS {
        let t0 = Instant::now();
        let b = store.block(l, Repl::default())?;
        for h in hs.iter_mut() {
            *h = b.forward(h)?;
        }
        eprintln!("[ppl] layer {l:2} {:.1}s", t0.elapsed().as_secs_f64());
    }
    let norm = store.final_norm()?;
    let head = store.lm_head()?;
    let (mut ce, mut hit, mut n) = (0f64, 0usize, 0usize);
    for (h, s) in hs.iter().zip(&seqs) {
        let x = final_norm(&h.narrow(0, 0, len - 1)?, &norm)?;
        let logits = x.matmul(&head.t()?)?;
        let tgt = Tensor::new(&s[1..], &store.dev)?;
        let c = candle_nn::loss::cross_entropy(&logits, &tgt)?.to_scalar::<f32>()? as f64;
        ce += c * (len - 1) as f64;
        let am: Vec<u32> = logits.argmax(D::Minus1)?.to_vec1()?;
        hit += am.iter().zip(&s[1..]).filter(|(a, b)| a == b).count();
        n += len - 1;
    }
    let ce = ce / n as f64;
    Ok(json!({
        "mean_ce_nats": ce, "top1": hit as f64 / n as f64, "tokens": n,
        "bar": PPL_BAR, "pass": ce <= PPL_BAR,
    }))
}

fn g0(m: &HashMap<String, String>, store: &Store, tok: &Tokenizer) -> Result<serde_json::Value> {
    let len: usize = num(m, "len", "512");
    let (ntr, nva, nev): (usize, usize, usize) = (
        num(m, "train-seqs", "48"),
        num(m, "val-seqs", "4"),
        num(m, "eval-seqs", "8"),
    );
    let steps: usize = num(m, "steps", "400");
    let lr: f64 = num(m, "lr", "1e-4");
    // Which replacements the distilled block carries: `all` (the G0 configuration) or `tern`
    // (ternary weights alone, to separate the weight error from the rest).
    let train_repl = match arg(m, "train-repl", "all") {
        "all" => Repl::all(),
        "tern" => Repl {
            tern: true,
            ..Repl::default()
        },
        o => panic!("--train-repl all|tern, not {o}"),
    };
    let mut targets: Vec<usize> = arg(m, "layers", "2,3")
        .split(',')
        .map(|s| s.parse().expect("--layers"))
        .collect();
    targets.sort();
    let top = *targets.last().unwrap();

    let mut seqs = windows(tok, arg(m, "train", ""), len, ntr + nva);
    seqs.extend(windows(tok, arg(m, "eval", ""), len, nev));
    let mut hs = embed(store, &seqs)?;
    let mut cap: HashMap<usize, Vec<(Tensor, Tensor)>> = HashMap::new();
    for l in 0..=top {
        let t0 = Instant::now();
        let b = store.block(l, Repl::default())?;
        let mut pairs = Vec::new();
        for h in hs.iter_mut() {
            let y = b.forward(h)?;
            if targets.contains(&l) {
                pairs.push((h.clone(), y.clone()));
            }
            *h = y;
        }
        if !pairs.is_empty() {
            cap.insert(l, pairs);
        }
        eprintln!(
            "[g0] reference layer {l} {:.1}s",
            t0.elapsed().as_secs_f64()
        );
    }
    drop(hs);

    let mut layers = Vec::new();
    for &l in &targets {
        let pairs = &cap[&l];
        let (train, rest) = pairs.split_at(ntr);
        let (val, eval) = rest.split_at(nva);
        let attn = l % 4 == 3;
        let mut attrib = serde_json::Map::new();
        let none = Repl::default();
        let one = |f: &dyn Fn(&mut Repl)| {
            let mut r = none;
            f(&mut r);
            r
        };
        let mut configs = vec![
            ("reference_self_check", none),
            ("ternary_weights", one(&|r| r.tern = true)),
            ("int8_activations", one(&|r| r.act8 = true)),
            ("pwl_gates", one(&|r| r.pwl = true)),
            ("entmax_router", one(&|r| r.router = true)),
        ];
        if attn {
            configs.push(("entmax_attention", one(&|r| r.attn = true)));
        }
        configs.push(("all_untrained", Repl::all()));
        for (name, r) in configs {
            let b = store.block(l, r)?;
            let e = rel(&b, eval)?;
            eprintln!("[g0] layer {l} {name}: {e:.4}");
            attrib.insert(name.into(), json!(e));
        }

        let mut b = store.block(l, train_repl)?;
        let (wv, sv) = b.make_trainable()?;
        let p = |lr| ParamsAdamW {
            lr,
            beta1: 0.9,
            beta2: 0.95,
            eps: 1e-8,
            weight_decay: 0.0,
        };
        let mut ow = AdamW::new(wv, p(lr))?;
        let mut os = AdamW::new(sv, p(lr * 100.0))?;
        let mut curve = Vec::new();
        let t0 = Instant::now();
        for step in 0..steps {
            let f = 0.5 * (1.0 + (std::f64::consts::PI * step as f64 / steps as f64).cos());
            ow.set_learning_rate(lr * f);
            os.set_learning_rate(lr * 100.0 * f);
            let (x, y) = &train[step % train.len()];
            let dr = (y - x)?;
            let dc = (b.forward(x)? - x)?;
            let loss = ((dc - &dr)?.sqr()?.sum_all()? / dr.sqr()?.sum_all()?)?;
            let grads = loss.backward()?;
            ow.step(&grads)?;
            os.step(&grads)?;
            if step % 50 == 49 || step + 1 == steps {
                let v = rel(&b, val)?;
                let tl = loss.to_scalar::<f32>()?.sqrt();
                eprintln!(
                    "[g0] layer {l} step {} train {tl:.4} val {v:.4} ({:.0}s)",
                    step + 1,
                    t0.elapsed().as_secs_f64()
                );
                curve.push(json!({"step": step + 1, "train_rel": tl, "val_rel": v}));
            }
        }
        let e = rel(&b, eval)?;
        let at: Vec<f32> = b.attn_t.to_vec1()?;
        let rt: Vec<f32> = b.router_t.to_vec1()?;
        eprintln!(
            "[g0] layer {l} G0 eval {e:.4} (bar {G0_BAR}) {}",
            if e <= G0_BAR { "PASS" } else { "FAIL" }
        );
        layers.push(json!({
            "layer": l, "kind": if attn { "full_attention" } else { "gated_deltanet" },
            "attribution_untrained": attrib, "curve": curve,
            "g0_eval_rel": e, "bar": G0_BAR, "pass": e <= G0_BAR,
            "attn_scale": at, "router_scale": rt,
        }));
    }
    Ok(
        json!({"len": len, "train_seqs": ntr, "val_seqs": nva, "eval_seqs": nev,
              "steps": steps, "lr": lr, "train_repl": format!("{train_repl:?}"),
              "layers": layers}),
    )
}

/// Untrained block error of each weight code on the eval book: the code alone, and the code with
/// every other replacement on (int8 activations, piecewise-linear gates, entmax). Ternary alone is
/// the row it is read against.
fn codes(m: &HashMap<String, String>, store: &Store, tok: &Tokenizer) -> Result<serde_json::Value> {
    let len: usize = num(m, "len", "512");
    let nev: usize = num(m, "eval-seqs", "8");
    let codes: Vec<WCode> = arg(
        m,
        "codes",
        "hopf:1,1,2,4;hopf:2,2,4,4;hopf:3,3,5,5;scalar:2;scalar:3;scalar:4",
    )
    .split(';')
    .map(WCode::parse)
    .collect();
    let mut targets: Vec<usize> = arg(m, "layers", "2,3")
        .split(',')
        .map(|s| s.parse().expect("--layers"))
        .collect();
    targets.sort();
    let top = *targets.last().unwrap();
    let seqs = windows(tok, arg(m, "eval", ""), len, nev);
    let mut hs = embed(store, &seqs)?;
    let mut layers = Vec::new();
    for l in 0..=top {
        let b = store.block(l, Repl::default())?;
        let mut pairs = Vec::new();
        for h in hs.iter_mut() {
            let y = b.forward(h)?;
            pairs.push((h.clone(), y.clone()));
            *h = y;
        }
        drop(b);
        if !targets.contains(&l) {
            continue;
        }
        let mut rows = Vec::new();
        let tern = rel(
            &store.block(
                l,
                Repl {
                    tern: true,
                    ..Repl::default()
                },
            )?,
            &pairs,
        )?;
        eprintln!("[codes] layer {l} ternary alone: {tern:.4}");
        for c in &codes {
            let t0 = Instant::now();
            let alone = rel(
                &store.block(
                    l,
                    Repl {
                        wcode: Some(*c),
                        ..Repl::default()
                    },
                )?,
                &pairs,
            )?;
            let all = rel(
                &store.block(
                    l,
                    Repl {
                        tern: false,
                        wcode: Some(*c),
                        ..Repl::all()
                    },
                )?,
                &pairs,
            )?;
            eprintln!(
                "[codes] layer {l} {} ({:.3} b/w): alone {alone:.4}, with all replacements {all:.4} ({:.0}s)",
                c.name(),
                c.bits_per_weight(),
                t0.elapsed().as_secs_f64()
            );
            rows.push(json!({"code": c.name(), "bits_per_weight": c.bits_per_weight(),
                "rel_alone": alone, "rel_all": all}));
        }
        layers.push(json!({"layer": l, "ternary_alone": tern, "codes": rows}));
    }
    Ok(json!({"len": len, "eval_seqs": nev, "bar": G0_BAR, "layers": layers}))
}

fn main() -> Result<()> {
    let argv: Vec<String> = std::env::args().collect();
    let mode = argv.get(1).cloned().unwrap_or_default();
    let mut m = HashMap::new();
    let mut i = 2;
    while i + 1 < argv.len() {
        let k = argv[i].trim_start_matches("--").to_string();
        m.insert(k, argv[i + 1].clone());
        i += 2;
    }
    let dev = Device::cuda_if_available(0)?;
    let store = Store::open(&PathBuf::from(arg(&m, "model", "")), &dev)?;
    let tok = Tokenizer::from_file(arg(&m, "tokenizer", "")).expect("tokenizer");
    let out = match mode.as_str() {
        "ppl" => ppl(&m, &store, &tok)?,
        "g0" => g0(&m, &store, &tok)?,
        "codes" => codes(&m, &store, &tok)?,
        _ => panic!("mode: ppl | g0 | codes"),
    };
    let s = serde_json::to_string_pretty(&out).unwrap();
    println!("{s}");
    if let Some(p) = m.get("out") {
        std::fs::write(p, &s)?;
    }
    Ok(())
}
