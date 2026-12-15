//! `ste-train`: D97 training-only float trainer for the MatMul-free LM. See `model.rs`.
//!
//! Subcommands: `train` (token files in, safetensors checkpoint and settings json out), `decode`
//! (greedy and norep3 stories from the five claude-532 openings), `parity` (Gate G: gradient checks
//! against finite differences in f64 and an overfit test), `port-loss` (Gate F: forward loss of a
//! reference checkpoint on one fixed batch).

mod export;
mod model;

use candle_core::{DType, Device, Tensor, D};
use model::{entmax15_loss, entmax15_root, scalar, AdamW, Mode, Model, Rec, Rng};
use std::collections::HashMap;
use std::time::Instant;

type Res<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Args(HashMap<String, String>);

impl Args {
    fn parse(a: &[String]) -> Res<Self> {
        let mut m = HashMap::new();
        let mut k = 0;
        while k < a.len() {
            let key = a[k].strip_prefix("--").ok_or_else(|| format!("expected --flag, got {}", a[k]))?;
            let val = a.get(k + 1).ok_or_else(|| format!("--{key} needs a value"))?;
            m.insert(key.to_owned(), val.clone());
            k += 2;
        }
        Ok(Self(m))
    }
    fn s(&self, k: &str) -> Res<String> {
        self.0.get(k).cloned().ok_or_else(|| format!("missing required flag --{k}").into())
    }
    fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> Res<T> {
        match self.0.get(k) {
            Some(v) => v.parse().map_err(|_| format!("--{k}: cannot parse {v}").into()),
            None => Ok(default),
        }
    }
    fn device(&self) -> Res<Device> {
        Ok(match self.0.get("device").map(String::as_str) {
            Some("cuda") => Device::new_cuda(0)?,
            Some("cpu") | None => Device::Cpu,
            Some(o) => return Err(format!("--device: {o} is not cpu or cuda").into()),
        })
    }
    fn rec(&self) -> Res<Rec> {
        Ok(match self.0.get("recur").map(String::as_str) {
            Some("naive") => Rec::Naive,
            Some("scan") | None => Rec::Scan,
            Some(o) => return Err(format!("--recur: {o} is not naive or scan").into()),
        })
    }
}

fn read_u16(path: &str) -> Res<Vec<u16>> {
    tokens_of(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?, path)
}

fn tokens_of(b: &[u8], path: &str) -> Res<Vec<u16>> {
    // Project token files start with a 64-byte header: "UORT", then the token count as a u64 at byte 8.
    // Runs 1 and 2 of claude-534 read that header as 32 tokens; skip it when it is there.
    let b = match b.get(..64) {
        Some(h) if &h[..4] == b"UORT" => {
            let n = u64::from_le_bytes(h[8..16].try_into().expect("8 bytes")) as usize;
            if b.len() != 64 + 2 * n {
                return Err(format!("{path}: header says {n} tokens, file has {} bytes", b.len()).into());
            }
            &b[64..]
        }
        _ => b,
    };
    Ok(b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect())
}

/// Offsets of the record starts (BOS, id 0) that leave room for one window of `seq + 1` tokens.
fn record_starts(src: &[u16], seq: usize) -> Vec<u32> {
    let end = src.len().saturating_sub(seq + 1);
    src[..end].iter().enumerate().filter(|(_, &t)| t == 0).map(|(i, _)| i as u32).collect()
}

/// Where each of `bs` windows starts: with chance `permille` in 1000 at a record start drawn from
/// `starts`, otherwise anywhere in the stream. With `permille` 0 the draws are the earlier ones.
fn offsets(n: usize, bs: usize, seq: usize, starts: &[u32], permille: usize, rng: &mut Rng) -> Vec<usize> {
    (0..bs)
        .map(|_| {
            if permille > 0 && !starts.is_empty() && rng.below(1000) < permille {
                starts[rng.below(starts.len())] as usize
            } else {
                rng.below(n - seq - 1)
            }
        })
        .collect()
}

/// `bs` windows of `seq + 1` tokens (see `offsets`): inputs `[bs, seq]` and next-token targets `[bs * seq]`.
fn batch(src: &[u16], bs: usize, seq: usize, starts: &[u32], permille: usize, rng: &mut Rng, dev: &Device) -> Res<(Tensor, Tensor)> {
    let (mut x, mut y) = (Vec::with_capacity(bs * seq), Vec::with_capacity(bs * seq));
    for i in offsets(src.len(), bs, seq, starts, permille, rng) {
        x.extend(src[i..i + seq].iter().map(|&t| u32::from(t)));
        y.extend(src[i + 1..i + seq + 1].iter().map(|&t| u32::from(t)));
    }
    Ok((Tensor::from_vec(x, (bs, seq), dev)?, Tensor::from_vec(y, bs * seq, dev)?))
}

fn loss_of(m: &Model, x: &Tensor, y: &Tensor, mode: Mode, rec: Rec) -> Res<(Tensor, Tensor)> {
    let z = m.forward(x, mode, rec)?.reshape(((), m.vocab))?;
    Ok((entmax15_loss(&z, y, 8192)?, z))
}

fn save(m: &Model, path: &str) -> Res<()> {
    let map: HashMap<String, Tensor> = m.params.iter().map(|(n, v)| (n.clone(), v.as_tensor().clone())).collect();
    candle_core::safetensors::save(&map, path)?;
    Ok(())
}

fn load(m: &Model, path: &str, dt: DType, dev: &Device) -> Res<()> {
    let map = candle_core::safetensors::load(path, &Device::Cpu)?;
    for (n, v) in &m.params {
        let t = map.get(n).ok_or_else(|| format!("{path}: no tensor {n}"))?;
        if t.dims() != v.dims() {
            return Err(format!("{path}: {n} has shape {:?}, model wants {:?}", t.dims(), v.dims()).into());
        }
        v.set(&t.to_dtype(dt)?.to_device(dev)?)?;
    }
    if map.len() != m.params.len() {
        return Err(format!("{path}: {} tensors, model has {}", map.len(), m.params.len()).into());
    }
    Ok(())
}

/// The assistant marker that ends every user turn in the chat records (proto2 layout).
const MARKER: [u16; 6] = [201, 35, 560, 652, 714, 28];

/// Index of the last marker token in `w`, if the marker occurs.
fn marker_end(w: &[u16]) -> Option<usize> {
    w.windows(MARKER.len()).position(|x| x == MARKER).map(|p| p + MARKER.len() - 1)
}

/// Loss weights for the `w.len() - 1` next-token targets of window `w`: 1 for the reply (every target after the
/// marker, up to and including the first end token, id 1), 0 for the user turn and anything after the reply.
/// A window without the marker has no weight.
fn reply_mask(w: &[u16]) -> Vec<f32> {
    let mut m = vec![0f32; w.len() - 1];
    if let Some(e) = marker_end(w) {
        for j in e..w.len() - 1 {
            m[j] = 1.0;
            if w[j + 1] == 1 {
                break;
            }
        }
    }
    m
}

/// `bs` whole-record windows from `order[*pos..]` (cycling): inputs `[bs, seq]`, targets `[bs * seq]` and the
/// reply mask of every row, flattened.
fn record_batch(src: &[u16], order: &[u32], pos: &mut usize, bs: usize, seq: usize, dev: &Device) -> Res<(Tensor, Tensor, Vec<f32>)> {
    let (mut x, mut y, mut mk) = (Vec::with_capacity(bs * seq), Vec::with_capacity(bs * seq), Vec::with_capacity(bs * seq));
    for _ in 0..bs {
        let i = order[*pos % order.len()] as usize;
        *pos += 1;
        let w = &src[i..i + seq + 1];
        x.extend(w[..seq].iter().map(|&t| u32::from(t)));
        y.extend(w[1..].iter().map(|&t| u32::from(t)));
        mk.extend(reply_mask(w));
    }
    Ok((Tensor::from_vec(x, (bs, seq), dev)?, Tensor::from_vec(y, bs * seq, dev)?, mk))
}

/// Mean entmax loss over the rows with weight 1 (`None` when no row has any).
fn masked_loss(m: &Model, x: &Tensor, y: &Tensor, mk: &[f32], rec: Rec) -> Res<Option<Tensor>> {
    let idx: Vec<u32> = mk.iter().enumerate().filter(|(_, &v)| v > 0.0).map(|(i, _)| i as u32).collect();
    if idx.is_empty() {
        return Ok(None);
    }
    let idx = Tensor::from_vec(idx.clone(), idx.len(), x.device())?;
    let z = m.forward(x, Mode::Ste, rec)?.reshape(((), m.vocab))?;
    Ok(Some(entmax15_loss(&z.index_select(&idx, 0)?, &y.index_select(&idx, 0)?, 8192)?))
}

/// Held-out reply loss given the record's own user turn and given another record's: window A's reply after
/// window B's user turn. Returns (own, swapped, windows used). A reply that depends on its question has a
/// larger swapped loss.
fn reply_gap(m: &Model, held: &[u16], starts: &[u32], seq: usize, rec: Rec, dev: &Device) -> Res<(f64, f64, usize)> {
    let (mut own, mut swp, mut n) = (0.0, 0.0, 0usize);
    for k in 0..starts.len().min(64) {
        let a = &held[starts[k] as usize..starts[k] as usize + seq + 1];
        let b = &held[starts[(k + 1) % starts.len()] as usize..starts[(k + 1) % starts.len()] as usize + seq + 1];
        let (Some(ea), Some(eb)) = (marker_end(a), marker_end(b)) else { continue };
        let mut w: Vec<u16> = b[..=eb].to_vec();
        w.extend(&a[ea + 1..]);
        w.truncate(seq + 1);
        if w.len() != seq + 1 {
            continue;
        }
        let mut one = |win: &[u16]| -> Res<Option<f64>> {
            let x = Tensor::from_vec(win[..seq].iter().map(|&t| u32::from(t)).collect::<Vec<_>>(), (1, seq), dev)?;
            let y = Tensor::from_vec(win[1..].iter().map(|&t| u32::from(t)).collect::<Vec<_>>(), seq, dev)?;
            Ok(match masked_loss(m, &x, &y, &reply_mask(win), rec)? {
                Some(l) => Some(scalar(&l.detach())?),
                None => None,
            })
        };
        if let (Some(lo), Some(ls)) = (one(a)?, one(&w)?) {
            own += lo;
            swp += ls;
            n += 1;
        }
    }
    Ok((own / n.max(1) as f64, swp / n.max(1) as f64, n))
}

/// The read's score gain and shift as the model constructor takes them from the environment.
fn env_read() -> (f64, bool) {
    (std::env::var("UOR_READ_GAIN").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0), std::env::var("UOR_READ_SHIFT").map_or(false, |v| v == "1"))
}

fn cmd_train(a: &Args) -> Res<()> {
    let dev = a.device()?;
    let (corpus, out) = (a.s("corpus-dir")?, a.s("out")?);
    let (d, layers, seq, bs) = (a.num("d", 512usize)?, a.num("layers", 8usize)?, a.num("seq", 256usize)?, a.num("batch", 48usize)?);
    let (lr0, minutes, max_steps, seed) = (a.num("lr", 4e-3f64)?, a.num("minutes", 45f64)?, a.num("max-steps", 0usize)?, a.num("seed", 1u64)?);
    let (warm, eval_every, vocab) = (a.num("warm", 200usize)?, a.num("eval-every", 1000usize)?, a.num("vocab", 4096usize)?);
    let rec = a.rec()?;
    std::fs::create_dir_all(&out)?;
    let train = read_u16(&format!("{corpus}/train.tokens.u16"))?;
    let held = read_u16(&format!("{corpus}/heldout.u16"))?;
    // `--record-starts PERMILLE`: that share of each batch's windows begins at a record start (BOS).
    let permille = a.num("record-starts", 0usize)?;
    if permille > 1000 {
        return Err("--record-starts is a share in 1000".into());
    }
    let starts = if permille > 0 { record_starts(&train, seq) } else { Vec::new() };
    let held_starts = record_starts(&held, seq);
    if permille > 0 && starts.is_empty() {
        return Err("--record-starts: the train stream has no BOS token".into());
    }
    // `--read 1`: a causal in-context read in every block (not in the port). `--reply-only 1`: every window is a
    // whole record from its start, in shuffled epochs, and the loss is on the reply tokens only.
    let read = a.num("read", 0usize)? != 0;
    let reply_only = a.num("reply-only", 0usize)? != 0;
    let mut order: Vec<u32> = if reply_only { record_starts(&train, seq) } else { Vec::new() };
    if reply_only {
        if order.is_empty() {
            return Err("--reply-only: the train stream has no BOS token".into());
        }
        let mut r = Rng(seed ^ 0x0DE7);
        for i in (1..order.len()).rev() {
            order.swap(i, r.below(i + 1));
        }
    }
    let mut pos = 0usize;
    let m = Model::new_read(vocab, d, layers, seed, DType::F32, &dev, read)?;
    // `--init CKPT`: start from saved weights; the optimizer state is fresh and the warmup is kept.
    let init = a.0.get("init").cloned();
    if let Some(p) = &init {
        load(&m, p, DType::F32, &dev)?;
    }
    let mut opt = AdamW::new(&m.params)?;
    let settings = serde_json::json!({
        "schema": "uor-r4.ste-train/1", "architecture": "matmul-free-lm (arXiv 2406.02528), claude-533 substitutions",
        "vocab": vocab, "d": d, "layers": layers, "mlp_inter": model::mlp_inter(d), "params": m.param_count(),
        "seq": seq, "batch": bs, "lr": lr0, "betas": [opt.b1, opt.b2], "adam_eps": opt.eps, "weight_decay": 0.0,
        "grad_clip": opt.clip, "warmup_steps": warm, "schedule": "cosine to 0.1 of lr over the run",
        "loss": "entmax15 Fenchel-Young", "dtype": "f32", "recurrence": format!("{rec:?}"), "minutes": minutes,
        "max_steps": max_steps, "seed": seed, "corpus_dir": corpus, "init": init, "train_tokens": train.len(), "heldout_tokens": held.len(),
        "read": read, "read_gain": env_read().0, "read_shift": env_read().1, "reply_only": reply_only, "record_starts_permille": permille, "train_record_starts": starts.len(), "heldout_record_starts": held_starts.len(),
    });
    std::fs::write(format!("{out}/settings.json"), serde_json::to_string_pretty(&settings)?)?;
    println!("{}", serde_json::json!({"event": "start", "settings": settings}));
    // `at_starts`: only windows that begin at a held-out record start; otherwise anywhere in the held-out stream.
    let evaluate = |m: &Model, at_starts: bool| -> Res<(f64, f64)> {
        let (hs, hp): (&[u32], usize) = if at_starts { (&held_starts, 1000) } else { (&[], 0) };
        let mut rng = Rng(0xE7A1);
        let (mut ls, mut acc) = (0.0, 0.0);
        // 512 held-out windows in 64 batches of 8: the forward keeps its graph, so 64 at once does not fit.
        for _ in 0..64 {
            let (x, y) = batch(&held, 8, seq, hs, hp, &mut rng, &dev)?;
            let (l, z) = loss_of(m, &x, &y, Mode::Ste, rec)?;
            ls += scalar(&l.detach())?;
            acc += scalar(&z.detach().argmax(D::Minus1)?.eq(&y)?.to_dtype(DType::F32)?.mean_all()?)?;
        }
        Ok((ls / 64.0, acc / 64.0))
    };
    let mut rng = Rng(seed ^ 0xDA7A);
    let (t0, budget) = (Instant::now(), minutes * 60.0);
    let (mut step, mut last_sec, mut last_step) = (0usize, 0.0f64, 0usize);
    loop {
        let el = t0.elapsed().as_secs_f64();
        let frac = if max_steps > 0 { step as f64 / max_steps as f64 } else { el / budget };
        if frac >= 1.0 {
            break;
        }
        let lr = lr0 * ((step + 1) as f64 / warm as f64).min(1.0) * (0.1 + 0.9 * 0.5 * (1.0 + (std::f64::consts::PI * frac).cos()));
        let (x, y, loss) = if reply_only {
            let (x, y, mk) = record_batch(&train, &order, &mut pos, bs, seq, &dev)?;
            match masked_loss(&m, &x, &y, &mk, rec)? {
                Some(l) => (x, y, l),
                None => continue,
            }
        } else {
            let (x, y) = batch(&train, bs, seq, &starts, permille, &mut rng, &dev)?;
            let (l, _) = loss_of(&m, &x, &y, Mode::Ste, rec)?;
            (x, y, l)
        };
        let gn = opt.step(&m.params, &loss, lr)?;
        step += 1;
        if step % 50 == 0 || step == 1 {
            let sec = t0.elapsed().as_secs_f64();
            let tps = ((step - last_step) * bs * seq) as f64 / (sec - last_sec).max(1e-9);
            (last_sec, last_step) = (sec, step);
            println!("{}", serde_json::json!({"event": "train", "step": step, "loss": scalar(&loss)?, "grad_norm": gn, "lr": lr,
                "sec": sec, "tokens": step * bs * seq, "tok_per_s": tps}));
        }
        // Free this step's graph before anything else is allocated: with it alive the evaluation ran
        // out of GPU memory at step 3000 of run1 (batch 32).
        drop((loss, x, y));
        if eval_every > 0 && step % eval_every == 0 {
            save(&m, &format!("{out}/model.safetensors"))?;
            let (vl, va) = evaluate(&m, false)?;
            println!("{}", serde_json::json!({"event": "val", "step": step, "val_loss": vl, "val_top1": va, "sec": t0.elapsed().as_secs_f64()}));
            (last_sec, last_step) = (t0.elapsed().as_secs_f64(), step);
        }
    }
    let train_sec = t0.elapsed().as_secs_f64();
    save(&m, &format!("{out}/model.safetensors"))?;
    if reply_only {
        let (own, swapped, n) = reply_gap(&m, &held, &held_starts, seq, rec, &dev)?;
        println!("{}", serde_json::json!({"event": "reply_gap", "own_question_loss": own, "other_question_loss": swapped, "windows": n}));
    }
    let (vl, va) = evaluate(&m, false)?;
    if !held_starts.is_empty() && !reply_only {
        let (sl, sa) = evaluate(&m, true)?;
        println!("{}", serde_json::json!({"event": "val_record_starts", "step": step, "val_loss": sl, "val_top1": sa, "windows": 512}));
    }
    println!("{}", serde_json::json!({"event": "final", "step": step, "val_loss": vl, "val_top1": va, "train_sec": train_sec,
        "tokens": step * bs * seq, "mean_tok_per_s": (step * bs * seq) as f64 / train_sec}));
    Ok(())
}

fn model_from_settings(a: &Args, dt: DType, dev: &Device) -> Res<Model> {
    let dir = a.s("run")?;
    let s: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/settings.json"))?)?;
    let g = |k: &str| s[k].as_u64().map(|v| v as usize).ok_or_else(|| format!("settings.json: no {k}"));
    if let Some(g) = s["read_gain"].as_f64() {
        std::env::set_var("UOR_READ_GAIN", g.to_string());
    }
    if let Some(sh) = s["read_shift"].as_bool() {
        std::env::set_var("UOR_READ_SHIFT", if sh { "1" } else { "0" });
    }
    let m = Model::new_read(g("vocab")?, g("d")?, g("layers")?, 0, dt, dev, s["read"].as_bool().unwrap_or(false))?;
    load(&m, &format!("{dir}/model.safetensors"), dt, dev)?;
    Ok(m)
}

fn cmd_decode(a: &Args) -> Res<()> {
    let dev = a.device()?;
    let (cap, label, rec) = (a.num("cap", 200usize)?, a.s("label")?, a.rec()?);
    let m = model_from_settings(a, DType::F32, &dev)?;
    let tok = uor_r4_tokenizer::ByteBpeTokenizer::from_tokenizer_json_bytes(&std::fs::read(a.s("tokenizer")?)?)
        .ok_or("tokenizer json did not load")?;
    // The claude-532 dialogue prefix: BOS, the user turn "Tell me a story.", the reply header.
    let mut base: Vec<u32> = vec![0, 55, 2728, 28];
    base.extend(tok.encode(" Tell me a story."));
    base.extend([201u32, 35, 560, 652, 714, 28]);
    let starts = ["", " Once upon a time", " One day, a little girl named Lily", " Tom and his dog went to the park.", " The sun was shining and"];
    // (heading, prefix ids before the forced start, forced reply start ids)
    let mut jobs: Vec<(String, Vec<u32>, Vec<u32>)> = Vec::new();
    if let Some(p) = a.0.get("prefixes") {
        // `--prefixes FILE`: one prompt per line, a name then its prefix token ids, space separated.
        for line in std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?.lines().filter(|l| !l.trim().is_empty()) {
            let mut w = line.split_whitespace();
            let name = w.next().ok_or("empty prefix line")?;
            let ids: Vec<u32> = w.map(|s| s.parse().map_err(|_| format!("{p}: {s} is not an id"))).collect::<Result<_, _>>()?;
            if ids.is_empty() || ids.iter().any(|&t| t as usize >= m.vocab) {
                return Err(format!("{p}: prompt {name} has no ids or an id outside the vocabulary").into());
            }
            jobs.push((format!("prompt {name}"), ids, Vec::new()));
        }
    } else {
        for (k, st) in starts.iter().enumerate() {
            let tag = if k == 0 { "(a)".to_owned() } else { format!("(b{k})") };
            let forced = if st.is_empty() { Vec::new() } else { tok.encode(st) };
            jobs.push((format!("prompt {tag}: user \"Tell me a story.\"; forced reply start {st:?}"), base.clone(), forced));
        }
    }
    for mode in ["greedy", "norep3"] {
        for (head, pre, forced) in &jobs {
            let mut seq: Vec<u32> = pre.iter().chain(forced).copied().collect();
            let prefix_len = seq.len();
            let mut out: Vec<u32> = Vec::new();
            let mut stop = "cap";
            for _ in 0..cap {
                let x = Tensor::from_vec(seq.clone(), (1, seq.len()), &dev)?;
                let z = m.forward(&x, Mode::Ste, rec)?.narrow(1, seq.len() - 1, 1)?.flatten_all()?.to_vec1::<f32>()?;
                let n = out.len();
                let banned = |t: u32| mode == "norep3" && n >= 2 && out.windows(3).any(|w| w[0] == out[n - 2] && w[1] == out[n - 1] && w[2] == t);
                // Highest logit over ids 1..vocab (id 0 is BOS); ties go to the lower id.
                let mut next = 0u32;
                for t in 1..m.vocab as u32 {
                    if !banned(t) && (next == 0 || z[t as usize] > z[next as usize]) {
                        next = t;
                    }
                }
                if next == 1 {
                    stop = "eos";
                    break;
                }
                if next == 0 {
                    stop = "no_candidate";
                    break;
                }
                out.push(next);
                seq.push(next);
            }
            let all: Vec<u32> = forced.iter().chain(&out).copied().collect();
            println!("=== {label} {mode} {head}");
            println!("PREFIX IDS ({prefix_len}): {:?}", &seq[..prefix_len]);
            println!("STOP: {stop}; NEW TOKENS: {}", out.len());
            println!("NEW IDS: {out:?}");
            println!("TEXT (forced start + new tokens):\n{}\n<<END>>", tok.decode(&all));
        }
    }
    Ok(())
}

/// `logits --run DIR --ids IDS.u32 --out F.f32`: float logits after every token of one id sequence,
/// for the comparison with the integer server (`export::compare`).
fn cmd_logits(a: &Args) -> Res<()> {
    let dev = a.device()?;
    let m = model_from_settings(a, DType::F32, &dev)?;
    let ids: Vec<u32> = std::fs::read(a.s("ids")?)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let n = ids.len();
    let z = m.forward(&Tensor::from_vec(ids, (1, n), &dev)?, Mode::Ste, a.rec()?)?.flatten_all()?.to_vec1::<f32>()?;
    let bytes: Vec<u8> = z.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(a.s("out")?, bytes)?;
    println!("{}", serde_json::json!({"event": "logits", "positions": n, "vocab": m.vocab}));
    Ok(())
}

/// Gate F: forward loss of a checkpoint on one fixed batch of `rows` windows of `seq + 1` u16 tokens.
fn cmd_port_loss(a: &Args) -> Res<()> {
    let dev = a.device()?;
    let (vocab, d, layers, rows, seq) = (a.num("vocab", 4096usize)?, a.num("d", 512usize)?, a.num("layers", 8usize)?, a.num("rows", 0usize)?, a.num("seq", 256usize)?);
    let dt = if a.num("f64", 0u8)? == 1 { DType::F64 } else { DType::F32 };
    let m = Model::new(vocab, d, layers, 0, dt, &dev)?;
    load(&m, &a.s("ckpt")?, dt, &dev)?;
    let ids = read_u16(&a.s("batch")?)?;
    let rows = if rows == 0 { ids.len() / (seq + 1) } else { rows };
    if ids.len() != rows * (seq + 1) {
        return Err(format!("batch has {} tokens, expected {rows} x {}", ids.len(), seq + 1).into());
    }
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for r in ids.chunks_exact(seq + 1) {
        x.extend(r[..seq].iter().map(|&t| u32::from(t)));
        y.extend(r[1..].iter().map(|&t| u32::from(t)));
    }
    let (x, y) = (Tensor::from_vec(x, (rows, seq), &dev)?, Tensor::from_vec(y, rows * seq, &dev)?);
    for rec in [Rec::Naive, Rec::Scan] {
        let (l, z) = loss_of(&m, &x, &y, Mode::Ste, rec)?;
        let top1 = scalar(&z.argmax(D::Minus1)?.eq(&y)?.to_dtype(DType::F32)?.mean_all()?)?;
        println!("{}", serde_json::json!({"event": "port-loss", "recurrence": format!("{rec:?}"), "dtype": format!("{dt:?}"),
            "rows": rows, "seq": seq, "loss": scalar(&l)?, "top1": top1, "params": m.param_count()}));
    }
    Ok(())
}

fn kind(name: &str) -> &'static str {
    const K: [(&str, &str); 12] = [
        ("embeddings", "embedding"), ("lower_bounds", "lower_bounds"), ("proj.norm.weight", "bitlinear_input_norm"),
        ("lm_head.norm", "bitlinear_input_norm"), ("i_proj.weight", "mixer_i_proj"), ("f_proj.weight", "mixer_f_proj_gate"),
        ("g_proj.weight", "mixer_g_proj"), ("o_proj.weight", "mixer_o_proj"), ("gate_proj.weight", "mlp_gate_proj"),
        ("down_proj.weight", "mlp_down_proj"), ("lm_head.weight", "lm_head"), ("norm.weight", "rmsnorm"),
    ];
    K.iter().find(|(p, _)| name.contains(p)).map_or("other", |(_, k)| k)
}

/// Gate G. Every check is on CPU; the gradient checks are in f64.
fn cmd_parity(a: &Args) -> Res<()> {
    let cpu = Device::Cpu;
    let dt = DType::F64;
    let mut rng = Rng(a.num("seed", 7u64)?);
    let mut fails = 0usize;
    let mut verdict = |name: &str, ok: bool, detail: serde_json::Value| {
        if !ok {
            fails += 1;
        }
        println!("{}", serde_json::json!({"check": name, "pass": ok, "detail": detail}));
    };
    let close = |g: f64, fd: f64| (g - fd).abs() <= 1e-7 + 1e-5 * g.abs().max(fd.abs());

    // 1. The loss alone: autograd gradient in the logits against central differences of the loss value.
    let (n, v) = (6usize, 37usize);
    let z0: Vec<f64> = (0..n * v).map(|_| rng.normal() * 3.0).collect();
    let y = Tensor::from_vec((0..n).map(|_| rng.below(v) as u32).collect::<Vec<_>>(), n, &cpu)?;
    let lz = |zv: &[f64]| -> Res<f64> { Ok(scalar(&entmax15_loss(&Tensor::from_vec(zv.to_vec(), (n, v), &cpu)?, &y, 4)?)?) };
    let zvar = candle_core::Var::from_tensor(&Tensor::from_vec(z0.clone(), (n, v), &cpu)?)?;
    let g = entmax15_loss(zvar.as_tensor(), &y, 4)?.backward()?;
    let g = g.get(&zvar).ok_or("no loss gradient")?.flatten_all()?.to_vec1::<f64>()?;
    let (mut worst, mut bad) = (0.0f64, 0usize);
    for j in 0..n * v {
        let (mut p, mut q) = (z0.clone(), z0.clone());
        p[j] += 1e-6;
        q[j] -= 1e-6;
        let fd = (lz(&p)? - lz(&q)?) / 2e-6;
        worst = worst.max((fd - g[j]).abs());
        if !close(g[j], fd) {
            bad += 1;
        }
    }
    let r = entmax15_root(&Tensor::from_vec(z0.clone(), (n, v), &cpu)?)?;
    let psum = r.sqr()?.sum_keepdim(D::Minus1)?.flatten_all()?.to_vec1::<f64>()?;
    let support = r.gt(0.0)?.to_dtype(dt)?.sum_keepdim(D::Minus1)?.flatten_all()?.to_vec1::<f64>()?;
    let psum_err = psum.iter().map(|s| (s - 1.0).abs()).fold(0.0, f64::max);
    verdict("entmax15_loss_gradient_vs_finite_differences", bad == 0 && psum_err < 1e-12,
        serde_json::json!({"coords": n * v, "bad": bad, "max_abs_diff": worst, "max_abs_prob_sum_minus_1": psum_err, "support_sizes": support}));

    // 2. The quantizers do what the reference says.
    let w = Tensor::from_vec((0..600).map(|_| rng.normal() * 0.05).collect::<Vec<f64>>(), (20, 30), &cpu)?;
    let s = scalar(&w.abs()?.mean_all()?)?;
    let lv = (model::weight_quant(&w)? / s)?.flatten_all()?.to_vec1::<f64>()?;
    let tern = lv.iter().all(|x| (x - x.round()).abs() < 1e-12 && x.abs() < 1.5);
    let counts: Vec<usize> = [-1.0, 0.0, 1.0].iter().map(|c| lv.iter().filter(|x| (*x - c).abs() < 1e-12).count()).collect();
    let xa = Tensor::from_vec((0..600).map(|_| rng.normal()).collect::<Vec<f64>>(), (20, 30), &cpu)?;
    let sc = (xa.abs()?.max_keepdim(D::Minus1)?.recip()? * 127.0)?;
    let av = model::activation_quant(&xa)?.broadcast_mul(&sc)?.flatten_all()?.to_vec1::<f64>()?;
    let ints = av.iter().all(|x| (x - x.round()).abs() < 1e-9 && (-128.0..=127.0).contains(&x.round()));
    verdict("quantizers_ternary_weights_and_8bit_activations", tern && ints,
        serde_json::json!({"weight_levels_minus1_0_plus1": counts, "activation_levels_integer_in_range": ints}));

    // 3. Whole model: straight-through gradient == gradient of the frozen-residual function, and that
    //    gradient == finite differences, for sampled coordinates of every parameter tensor.
    let (vocab, d, layers, bsz, t) = (41usize, 16usize, 3usize, 3usize, 12usize);
    let per = a.num("coords", 6usize)?;
    for rec in [Rec::Naive, Rec::Scan] {
        let m = Model::new(vocab, d, layers, 11, dt, &cpu)?;
        for (name, var) in &m.params {
            // Move every tensor off its symmetric start so no gradient is zero by construction.
            let spread = if name.contains("norm.weight") || name == "lower_bounds" { 0.3 } else { 0.0 };
            let boost = if name.ends_with("proj.weight") || name == "lm_head.weight" { 4.0 } else { 1.0 };
            let cur = var.flatten_all()?.to_vec1::<f64>()?;
            let nv: Vec<f64> = cur.iter().map(|c| c * boost + spread * rng.normal()).collect();
            var.set(&Tensor::from_vec(nv, var.dims(), &cpu)?)?;
        }
        let x = Tensor::from_vec((0..bsz * t).map(|_| rng.below(vocab) as u32).collect::<Vec<_>>(), (bsz, t), &cpu)?;
        let yy = Tensor::from_vec((0..bsz * t).map(|_| rng.below(vocab) as u32).collect::<Vec<_>>(), bsz * t, &cpu)?;
        let (l_ste, _) = loss_of(&m, &x, &yy, Mode::Capture, rec)?;
        let g_ste = l_ste.backward()?;
        let (l_fro, _) = loss_of(&m, &x, &yy, Mode::Frozen, rec)?;
        let g_fro = l_fro.backward()?;
        let mut by_kind: std::collections::BTreeMap<&str, (usize, usize, f64, f64)> = Default::default();
        let mut ste_vs_frozen = 0.0f64;
        for (name, var) in &m.params {
            let gs = g_ste.get(var).ok_or_else(|| format!("no gradient for {name}"))?.flatten_all()?.to_vec1::<f64>()?;
            let gf = g_fro.get(var).ok_or_else(|| format!("no gradient for {name}"))?.flatten_all()?.to_vec1::<f64>()?;
            ste_vs_frozen = gs.iter().zip(&gf).map(|(p, q)| (p - q).abs()).fold(ste_vs_frozen, f64::max);
            let base = var.flatten_all()?.to_vec1::<f64>()?;
            let e = by_kind.entry(kind(name)).or_insert((0, 0, 0.0, 0.0));
            for _ in 0..per {
                // An embedding row of a token that is not in the batch has a gradient that is exactly
                // zero, which tests nothing: draw embedding coordinates from the rows the batch uses.
                let j = if name == "embeddings.weight" {
                    let ids = x.flatten_all()?.to_vec1::<u32>()?;
                    let width = var.dims()[1];
                    ids[rng.below(ids.len())] as usize * width + rng.below(width)
                } else {
                    rng.below(base.len())
                };
                let mut eval = |delta: f64| -> Res<f64> {
                    let mut p = base.clone();
                    p[j] += delta;
                    var.set(&Tensor::from_vec(p, var.dims(), &cpu)?)?;
                    Ok(scalar(&loss_of(&m, &x, &yy, Mode::Frozen, rec)?.0)?)
                };
                let fd = (eval(1e-6)? - eval(-1e-6)?) / 2e-6;
                e.0 += 1;
                if !close(gf[j], fd) {
                    e.1 += 1;
                }
                e.2 = e.2.max((gf[j] - fd).abs());
                e.3 = e.3.max(gf[j].abs());
            }
            var.set(&Tensor::from_vec(base, var.dims(), &cpu)?)?;
        }
        let bad: usize = by_kind.values().map(|e| e.1).sum();
        let zero_kinds: Vec<&str> = by_kind.iter().filter(|(_, e)| e.3 == 0.0).map(|(k, _)| *k).collect();
        let detail: Vec<_> = by_kind.iter().map(|(k, e)| serde_json::json!({"op": k, "coords": e.0, "bad": e.1, "max_abs_diff": e.2, "max_abs_grad": e.3})).collect();
        verdict(&format!("model_gradient_vs_finite_differences_{rec:?}"), bad == 0 && zero_kinds.is_empty() && ste_vs_frozen == 0.0,
            serde_json::json!({"loss_ste": scalar(&l_ste)?, "loss_frozen": scalar(&l_fro)?, "max_abs_ste_minus_frozen_gradient": ste_vs_frozen,
                "ops_with_all_zero_gradient": zero_kinds, "by_op": detail}));
        if rec == Rec::Naive {
            let zn = m.forward(&x, Mode::Ste, Rec::Naive)?;
            let zs = m.forward(&x, Mode::Ste, Rec::Scan)?;
            let diff = scalar(&(zn - zs)?.abs()?.flatten_all()?.max(0)?)?;
            verdict("recurrence_scan_equals_naive_f64", diff < 1e-9, serde_json::json!({"max_abs_logit_diff": diff}));
        }
    }

    // 3b. With the head weights at zero every logit is 0, so the loss must be the uniform value
    //     (1 - V^-0.5) / 0.75 whatever the targets are.
    for (vv, dtv) in [(41usize, DType::F64), (4096usize, DType::F64), (4096usize, DType::F32)] {
        let m = Model::new(vv, 16, 2, 13, dtv, &cpu)?;
        let stock = {
            let x = Tensor::from_vec((0..24).map(|_| rng.below(vv) as u32).collect::<Vec<_>>(), (2, 12), &cpu)?;
            let yy = Tensor::from_vec((0..24).map(|_| rng.below(vv) as u32).collect::<Vec<_>>(), 24, &cpu)?;
            let before = scalar(&loss_of(&m, &x, &yy, Mode::Ste, Rec::Scan)?.0)?;
            for (name, var) in &m.params {
                if name == "lm_head.weight" {
                    var.set(&var.zeros_like()?)?;
                }
            }
            (before, scalar(&loss_of(&m, &x, &yy, Mode::Ste, Rec::Scan)?.0)?)
        };
        let want = (1.0 - (vv as f64).powf(-0.5)) / 0.75;
        let tol = if dtv == DType::F64 { 1e-12 } else { 1e-5 };
        verdict(&format!("zero_head_loss_is_uniform_value_v{vv}_{dtv:?}"), (stock.1 - want).abs() < tol,
            serde_json::json!({"loss_with_initialised_head": stock.0, "loss_with_zero_head": stock.1, "uniform_value": want}));
    }

    // 4. Overfit one batch of real tokens (f32, the training dtype and code path).
    let steps = a.num("overfit-steps", 300usize)?;
    if steps > 0 {
        let dev = a.device()?;
        let train = read_u16(&format!("{}/train.tokens.u16", a.s("corpus-dir")?))?;
        let (od, ol, seq, bsz) = (a.num("d", 256usize)?, a.num("layers", 4usize)?, 256usize, 16usize);
        let m = Model::new(4096, od, ol, 3, DType::F32, &dev)?;
        let mut opt = AdamW::new(&m.params)?;
        let (x, yy) = batch(&train[..2_000_000], bsz, seq, &[], 0, &mut Rng(5), &dev)?;
        let (mut first, mut last, t0) = (0.0, 0.0, Instant::now());
        for s in 0..steps {
            let (l, _) = loss_of(&m, &x, &yy, Mode::Ste, a.rec()?)?;
            last = scalar(&l)?;
            if s == 0 {
                first = last;
            }
            if s % 25 == 0 {
                println!("{}", serde_json::json!({"event": "overfit", "step": s, "loss": last, "sec": t0.elapsed().as_secs_f64()}));
            }
            opt.step(&m.params, &l, 4e-3 * ((s + 1) as f64 / 20.0).min(1.0))?;
        }
        let (l, z) = loss_of(&m, &x, &yy, Mode::Ste, a.rec()?)?;
        let top1 = scalar(&z.argmax(D::Minus1)?.eq(&yy)?.to_dtype(DType::F32)?.mean_all()?)?;
        verdict("overfit_one_batch", scalar(&l)? < 0.05,
            serde_json::json!({"tokens": bsz * seq, "d": od, "layers": ol, "params": m.param_count(), "steps": steps, "first_loss": first,
                "last_train_step_loss": last, "final_loss": scalar(&l)?, "final_top1": top1, "bar": 0.05, "sec": t0.elapsed().as_secs_f64()}));
    }
    println!("{}", serde_json::json!({"gate": "G", "failed_checks": fails}));
    if fails > 0 {
        return Err(format!("{fails} parity check(s) failed").into());
    }
    Ok(())
}

/// `tok-encode --tokenizer T --file F`: one line of ids per text line of F (a literal `\\n` in a line is a
/// line break). `tok-decode --tokenizer T --file F`: one text block per line of space-separated ids.
fn cmd_tok(a: &Args, encode: bool) -> Res<()> {
    let tok = uor_r4_tokenizer::ByteBpeTokenizer::from_tokenizer_json_bytes(&std::fs::read(a.s("tokenizer")?)?)
        .ok_or("tokenizer json did not load")?;
    for line in std::fs::read_to_string(a.s("file")?)?.lines() {
        if encode {
            let ids: Vec<String> = tok.encode(&line.replace("\\n", "\n")).iter().map(u32::to_string).collect();
            println!("{}", ids.join(" "));
        } else {
            let ids: Vec<u32> = line.split_whitespace().map(str::parse).collect::<Result<_, _>>()?;
            println!("{}\n<<END>>", tok.decode(&ids));
        }
    }
    Ok(())
}

/// `profile --device D --batch B [--steps N]`: wall time of one training step split into forward, loss,
/// backward and optimizer, on random ids. Each phase ends by reading a scalar, which makes a GPU finish.
fn cmd_profile(a: &Args) -> Res<()> {
    let dev = a.device()?;
    let (d, layers, seq, bs) = (a.num("d", 512usize)?, a.num("layers", 8usize)?, a.num("seq", 256usize)?, a.num("batch", 32usize)?);
    let (steps, vocab, rec) = (a.num("steps", 10usize)?, a.num("vocab", 4096usize)?, a.rec()?);
    let m = Model::new(vocab, d, layers, 1, DType::F32, &dev)?;
    let mut opt = AdamW::new(&m.params)?;
    let mut rng = Rng(7);
    let mut t = [0.0f64; 6];
    for step in 0..steps + 2 {
        let x = Tensor::from_vec((0..bs * seq).map(|_| rng.below(vocab) as u32).collect::<Vec<_>>(), (bs, seq), &dev)?;
        let y = Tensor::from_vec((0..bs * seq).map(|_| rng.below(vocab) as u32).collect::<Vec<_>>(), bs * seq, &dev)?;
        let t0 = Instant::now();
        let z = m.forward(&x, Mode::Ste, rec)?.reshape(((), vocab))?;
        scalar(&z.detach().sum_all()?)?;
        let t1 = Instant::now();
        let root = entmax15_root(&z.detach())?;
        scalar(&root.sum_all()?)?;
        drop(root);
        let t2 = Instant::now();
        let l = entmax15_loss(&z, &y, 8192)?;
        scalar(&l.detach())?;
        let t3 = Instant::now();
        let g = l.backward()?;
        scalar(&g.get(&m.params[0].1).ok_or("no gradient")?.sum_all()?)?;
        let t4 = Instant::now();
        drop(g);
        opt.step(&m.params, &l, 1e-4)?;
        scalar(&m.params[0].1.as_tensor().sum_all()?)?;
        let t5 = Instant::now();
        if step >= 2 {
            let p = [t1 - t0, t2 - t1, t3 - t2, t4 - t3, t5 - t4, t5 - t0].map(|v| v.as_secs_f64());
            for (acc, v) in t.iter_mut().zip(p) {
                *acc += v;
            }
        }
    }
    let ms = t.map(|v| v / steps as f64 * 1e3);
    // The optimizer call repeats the backward pass, so its own share is the call minus one backward.
    println!("{}", serde_json::json!({"event": "profile", "batch": bs, "seq": seq, "d": d, "layers": layers, "recurrence": format!("{rec:?}"),
        "steps": steps, "ms_forward": ms[0], "ms_entmax_root_alone": ms[1], "ms_loss": ms[2], "ms_backward": ms[3],
        "ms_optimizer_call_with_its_backward": ms[4], "ms_optimizer_minus_backward": ms[4] - ms[3],
        "ms_train_step_estimate": ms[0] + ms[2] + ms[4], "tok_per_s_estimate": (bs * seq) as f64 / ((ms[0] + ms[2] + ms[4]) / 1e3)}));
    Ok(())
}

/// Synthetic mechanism tests (no corpus). `recall`: K distinct keys (ids 0..512) each followed by a value (ids
/// 512..1024), the query marker 1024, then one of the keys; the answer is its value, scored at the last position.
/// `copy`: 16 tokens, the marker, then the same tokens; the copy is scored. Returns inputs, targets, the window
/// length and the number of scored positions (the last ones).
fn synth_batch(task: &str, k: usize, alpha: usize, bs: usize, rng: &mut Rng, dev: &Device) -> Res<(Tensor, Tensor, usize, usize)> {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let (t, nt) = if task == "recall" { (2 * k + 2, 1) } else { (32, 16) };
    for _ in 0..bs {
        if task == "recall" {
            let mut pool: Vec<u32> = (0..alpha as u32).collect();
            let mut kv = Vec::with_capacity(k);
            for i in 0..k {
                let j = i + rng.below(alpha - i);
                pool.swap(i, j);
                kv.push((pool[i], 512 + rng.below(alpha) as u32));
            }
            for &(a, b) in &kv {
                x.extend([a, b]);
            }
            let q = kv[rng.below(k)];
            x.extend([1024, q.0]);
            y.push(q.1);
        } else {
            let a: Vec<u32> = (0..16).map(|_| rng.below(alpha) as u32).collect();
            x.extend(&a);
            x.push(1024);
            x.extend(&a[..15]);
            y.extend(&a);
        }
    }
    Ok((Tensor::from_vec(x, (bs, t), dev)?, Tensor::from_vec(y, bs * nt, dev)?, t, nt))
}

fn cmd_synth(a: &Args) -> Res<()> {
    let (task, k) = (a.num("task", "recall".to_owned())?, a.num("k", 4usize)?);
    if task != "recall" && task != "copy" {
        return Err("--task is recall or copy".into());
    }
    let (d, layers, steps, bs) = (a.num("d", 128usize)?, a.num("layers", 2usize)?, a.num("steps", 2000usize)?, a.num("batch", 64usize)?);
    let alpha = a.num("alpha", 512usize)?;
    if alpha > 512 || (task == "recall" && k > alpha) {
        return Err("--alpha is at most 512 and at least k".into());
    }
    let (lr0, seed, every, read) = (a.num("lr", 2e-3f64)?, a.num("seed", 1u64)?, a.num("eval-every", 250usize)?, a.num("read", 0usize)? != 0);
    let (dev, rec) = (a.device()?, a.rec()?);
    let m = Model::new_read(1026, d, layers, seed, DType::F32, &dev, read)?;
    let mut opt = AdamW::new(&m.params)?;
    let s0 = if task == "recall" { 512 } else { 0 };
    println!("{}", serde_json::json!({"event": "start", "task": task, "k": k, "read": read, "d": d, "layers": layers, "params": m.param_count(), "steps": steps, "batch": bs, "lr": lr0,
        "alpha": alpha, "chance": 1.0 / alpha as f64}));
    let eval = |m: &Model| -> Res<f64> {
        let mut rng = Rng(0x5EED_0000 + k as u64);
        let (mut ok, mut n) = (0.0, 0.0);
        for _ in 0..8 {
            let (x, y, t, nt) = synth_batch(&task, k, alpha, 250, &mut rng, &dev)?;
            let z = m.forward(&x, Mode::Ste, rec)?.narrow(1, t - nt, nt)?.narrow(2, s0, alpha)?.argmax(D::Minus1)?.flatten_all()?;
            let (zv, yv) = (z.to_vec1::<u32>()?, y.to_vec1::<u32>()?);
            ok += zv.iter().zip(&yv).filter(|(p, t)| **p + s0 as u32 == **t).count() as f64;
            n += (250 * nt) as f64;
        }
        Ok(ok / n)
    };
    let mut rng = Rng(seed ^ 0xA11CE);
    let t0 = Instant::now();
    for step in 1..=steps {
        let frac = step as f64 / steps as f64;
        let lr = lr0 * (step as f64 / 100.0).min(1.0) * (0.1 + 0.9 * 0.5 * (1.0 + (std::f64::consts::PI * frac).cos()));
        let (x, y, t, nt) = synth_batch(&task, k, alpha, bs, &mut rng, &dev)?;
        let z = m.forward(&x, Mode::Ste, rec)?.narrow(1, t - nt, nt)?.contiguous()?.reshape((bs * nt, 1026))?;
        let loss = entmax15_loss(&z, &y, 8192)?;
        let gn = opt.step(&m.params, &loss, lr)?;
        if step % every == 0 || step == steps {
            println!("{}", serde_json::json!({"event": "eval", "step": step, "loss": scalar(&loss)?, "grad_norm": gn, "acc": eval(&m)?, "sec": t0.elapsed().as_secs_f64()}));
        }
    }
    if let Some(dir) = a.0.get("save") {
        std::fs::create_dir_all(dir)?;
        save(&m, &format!("{dir}/model.safetensors"))?;
        let (rg, rs) = env_read();
        std::fs::write(format!("{dir}/settings.json"), serde_json::to_string_pretty(&serde_json::json!({"vocab": 1026, "d": d, "layers": layers, "read": read, "read_gain": rg, "read_shift": rs}))?)?;
    }
    Ok(())
}

fn main() -> Res<()> {
    let argv: Vec<String> = std::env::args().collect();
    let cmd = argv.get(1).map(String::as_str).unwrap_or("");
    let rest = Args::parse(argv.get(2..).unwrap_or(&[]))?;
    match cmd {
        "train" => cmd_train(&rest),
        "decode" => cmd_decode(&rest),
        "parity" => cmd_parity(&rest),
        "port-loss" => cmd_port_loss(&rest),
        "export" => {
            // `--read 1 --read-gain G --read-shift 0|1`: the checkpoint has the causal read (as trained with the
            // same UOR_READ_GAIN and UOR_READ_SHIFT); the file is then UORTRN02.
            let read = (rest.num("read", 0usize)? != 0).then(|| -> Res<(f64, bool)> { Ok((rest.num("read-gain", 1.0f64)?, rest.num("read-shift", 0usize)? != 0)) }).transpose()?;
            export::export(&rest.s("ckpt")?, rest.num("vocab", 4096usize)?, rest.num("d", 512usize)?, rest.num("layers", 8usize)?, read, &rest.s("out")?)
        }
        "compare" => export::compare(&rest.s("float")?, &rest.s("int")?, rest.num("vocab", 4096usize)?),
        "logits" => cmd_logits(&rest),
        "profile" => cmd_profile(&rest),
        "synth" => cmd_synth(&rest),
        "tok-encode" => cmd_tok(&rest, true),
        "tok-decode" => cmd_tok(&rest, false),
        _ => Err("usage: ste-train train|decode|parity|port-loss|export|logits|compare --flag value ...".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{offsets, record_starts, tokens_of};
    use crate::model::Rng;

    #[test]
    fn record_start_windows_begin_with_bos() {
        // Records of 7 tokens: BOS then six others.
        let src: Vec<u16> = (0..700u16).map(|i| if i % 7 == 0 { 0 } else { 5 + i % 7 }).collect();
        let starts = record_starts(&src, 16);
        assert!(!starts.is_empty() && starts.iter().all(|&s| src[s as usize] == 0 && s as usize + 17 <= src.len()));
        let all = offsets(src.len(), 400, 16, &starts, 1000, &mut Rng(3));
        assert!(all.iter().all(|&o| src[o] == 0));
        let half = offsets(src.len(), 4000, 16, &starts, 500, &mut Rng(3));
        let at_bos = half.iter().filter(|&&o| src[o] == 0).count();
        // Half by choice plus a seventh of the rest by chance: about 2,290 of 4,000.
        assert!((2100..2500).contains(&at_bos), "{at_bos}");
        // Share 0 draws exactly what the trainer drew before the option existed.
        let mut r = Rng(9);
        let want: Vec<usize> = (0..8).map(|_| r.below(src.len() - 17)).collect();
        assert_eq!(offsets(src.len(), 8, 16, &starts, 0, &mut Rng(9)), want);
    }

    fn file(count: u64, tokens: &[u16]) -> Vec<u8> {
        let mut b = vec![0u8; 64];
        b[..4].copy_from_slice(b"UORT");
        b[8..16].copy_from_slice(&count.to_le_bytes());
        b.extend(tokens.iter().flat_map(|t| t.to_le_bytes()));
        b
    }

    #[test]
    fn token_file_header_is_skipped() {
        assert_eq!(tokens_of(&file(3, &[7, 8, 9]), "t").unwrap(), vec![7, 8, 9]);
        // No magic: every byte pair is a token, as for the port's files.
        assert_eq!(tokens_of(&[7, 0, 8, 0], "t").unwrap(), vec![7, 8]);
    }

    #[test]
    fn token_file_with_wrong_count_is_refused() {
        assert!(tokens_of(&file(4, &[7, 8, 9]), "t").is_err());
        assert!(tokens_of(&file(2, &[7, 8, 9]), "t").is_err());
    }
}

#[cfg(test)]
mod reply_tests {
    use super::{reply_mask, MARKER};

    #[test]
    fn reply_mask_covers_only_the_reply_up_to_the_end_token() {
        // BOS, three user tokens, the marker, reply 7 8 9, EOS (id 1), then the next record's BOS and a token.
        let mut w: Vec<u16> = vec![0, 50, 51, 52];
        w.extend(MARKER);
        w.extend([7, 8, 9, 1, 0, 60]);
        let m = reply_mask(&w);
        assert_eq!(m.len(), w.len() - 1);
        let first = 4 + MARKER.len() - 1; // the last marker token predicts the first reply token
        assert!(m[..first].iter().all(|&v| v == 0.0), "user turn must not be scored");
        assert_eq!(&m[first..first + 4], &[1.0, 1.0, 1.0, 1.0], "7 8 9 and the end token are scored");
        assert!(m[first + 4..].iter().all(|&v| v == 0.0), "nothing after the end token is scored");
        assert!(reply_mask(&[0, 5, 6, 7]).iter().all(|&v| v == 0.0), "a window without the marker has no weight");
    }
}
