//! claude-505 slot usage: the fraction of PKM table slots a trained UORBFY04 model reads on the
//! first `--records` DEV-tune records. A slot counts as read when its value row receives a
//! non-zero integer gradient from at least one target (the trainer's own backward pass,
//! `accumulate_sequence_grad`). A slot picked with a weight that rounds to zero is not counted,
//! so this is a lower bound on slots selected. No model is changed; nothing is written but the
//! JSON report. DEV-test is never opened: the tool takes the DEV-tune token file by path and
//! refuses any path whose name does not start with `dev-tune`.
use sha2::{Digest, Sha256};
use std::{env, fs, thread};
use uor_r4_native_vector::butterfly_rotor_v4::{ButterflyV4Grad, ButterflyV4Model};

type R<T> = Result<T, String>;

fn flag(args: &[String], k: &str) -> R<String> {
    args.iter()
        .position(|a| a == k)
        .and_then(|i| args.get(i + 1).cloned())
        .ok_or_else(|| format!("missing {k}"))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}

fn run() -> R<()> {
    let args: Vec<String> = env::args().collect();
    let model_path = flag(&args, "--model")?;
    let dev = flag(&args, "--dev")?;
    let n_rec: usize = flag(&args, "--records")?.parse().map_err(|_| "--records")?;
    let threads: usize = flag(&args, "--threads")?.parse().map_err(|_| "--threads")?;
    let out = flag(&args, "--out")?;
    let base = std::path::Path::new(&dev).file_name().and_then(|s| s.to_str()).unwrap_or("");
    if !base.starts_with("dev-tune") {
        return Err("refusing a token file that is not dev-tune".into());
    }
    let raw = fs::read(&model_path).map_err(|e| e.to_string())?;
    let model_sha = hex::encode(Sha256::digest(&raw));
    let model = ButterflyV4Model::from_bytes(&raw).map_err(|e| e.to_string())?;
    let bytes = fs::read(&dev).map_err(|e| e.to_string())?;
    let toks: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    // Records are BOS(=0)-delimited; take the first `n_rec`.
    let mut starts: Vec<usize> = toks.iter().enumerate().filter(|(_, &t)| t == 0).map(|(i, _)| i).collect();
    starts.push(toks.len());
    let n = n_rec.min(starts.len() - 1);
    let recs: Vec<(usize, usize)> = (0..n).map(|i| (starts[i], starts[i + 1])).collect();
    let cfg = model.cfg;
    let (heads, sk, hd, layers) = (cfg.pkm_heads, cfg.pkm_sub_keys, cfg.pkm_head_dim(), cfg.layers);
    let slots = heads * sk * sk;
    let chunk = recs.len().div_ceil(threads.max(1));
    let used: Vec<Vec<bool>> = thread::scope(|s| {
        let hs: Vec<_> = recs
            .chunks(chunk.max(1))
            .map(|part| {
                let (model, toks) = (&model, &toks);
                s.spawn(move || -> R<Vec<Vec<bool>>> {
                    let mut used = vec![vec![false; slots]; layers];
                    for &(a, b) in part {
                        let t = &toks[a..b];
                        let mut mask = vec![1u8; t.len()];
                        mask[0] = 0;
                        let mut g = ButterflyV4Grad::zeros(cfg);
                        model.accumulate_sequence_grad(t, &mask, &mut g).map_err(|e| e.to_string())?;
                        for (l, lg) in g.g_layers.iter().enumerate() {
                            for (sl, u) in used[l].iter_mut().enumerate() {
                                if !*u && lg.g_pkm_values[sl * hd..(sl + 1) * hd].iter().any(|&v| v != 0) {
                                    *u = true;
                                }
                            }
                        }
                    }
                    Ok(used)
                })
            })
            .collect();
        let mut all = vec![vec![false; slots]; layers];
        for h in hs {
            let part = h.join().expect("thread").expect("grad");
            for l in 0..layers {
                for i in 0..slots {
                    all[l][i] |= part[l][i];
                }
            }
        }
        all
    });
    let per_layer: Vec<usize> = used.iter().map(|v| v.iter().filter(|&&u| u).count()).collect();
    let total: usize = per_layer.iter().sum();
    let targets: usize = recs.iter().map(|(a, b)| b - a - 1).sum();
    let j = serde_json::json!({
        "schema": "uor-r4.claude505-slot-usage/1",
        "model_sha256": model_sha,
        "pkm_sub_keys": sk, "pkm_heads": heads, "layers": layers, "slots_per_layer": slots,
        "records": recs.len(), "targets": targets,
        "used_per_layer": per_layer,
        "used_total": total, "slots_total": slots * layers,
        "used_permille": total * 1000 / (slots * layers),
        "rule": "slot counted when its value row gets a non-zero integer gradient (lower bound on selection)"
    });
    fs::write(&out, serde_json::to_string_pretty(&j).unwrap()).map_err(|e| e.to_string())?;
    println!("{}", j);
    Ok(())
}
