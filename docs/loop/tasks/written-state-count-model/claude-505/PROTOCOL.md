# claude-505 PROTOCOL — Q1 table-size scaling, fixed before any full run [claude]

ORDER: `docs/loop/tasks/written-state-count-model/claude-505/ORDER.md` (on `claude/bet3-q1-scaling`, PR 4552). Where this file and the ORDER differ, the ORDER wins. This file settles the red team's UNVERIFIED items and records the 2M-token timings and the cost projection. Nothing below was tuned on DEV-tune. The count reference T2 is called "the two-token (order-2) table" in this unit, never "bigram".

## 1. The trainer, and how sub-keys are set (no crate edit)
- Trainer: the `claude-454` crate `docs/loop/tasks/end-to-end-integration/claude-454/butterfly-v4/`, the one that built `c0`, at `origin/main` `495d91582`. No file under it or under `crates/` is changed.
- `--pkm-sub-keys N` is a command-line flag of `train-int` (`main.rs:1831`), passed into `ButterflyV4Config { pkm_sub_keys }` (`main.rs:2042`). The crate accepts `2..=64` (`butterfly_rotor_v4.rs:423`). So `sk16`, `sk32` and `sk64` are config-only.
- Build: `cargo build --release --features cuda`, `UOR_NVCC_ARCH=compute_89`, `CUDA_DISABLE_PTX_JIT=1`, on the pod. Binary and cubin hashes: §6.

## 2. The c0 recipe, minus the told-fact slice
`c0`'s command (`claude-454/dispatch.sh:272-283`, report `20261130-claude-454-run2/evidence/v4k_d1024_l6_h8sk16_lookback0_report.json`, config `artifact_sha256 21677385…`) with exactly two changes: the three `--sft-mix-*` flags are dropped, and `--pkm-sub-keys` and `--seed` vary by arm and seed.

```
train-int --corpus-dir <proto2 corpus> --heldout <chat-v0-p2/heldout.u16> --tokenizer <tokenizer.json> --m2-dir <m2-fresh256>
  --dim 1024 --layers 6 --reglu-branches 4 --pkm-heads 8 --pkm-sub-keys {16,32,64}
  --carry-band 0 --vocab-table sorted --lookback 0
  --loss-k 64 --pretrain-tokens 200000000 --pretrain-stages 2 --sft-tokens 50000000 --sft-eos-shift 2
  --batch 170 --seq-len 512 --lr-q8 8192 --wd-shift 20 --eps 16 --seed {SEED}
  --stage-ckpt-dir <run>/stages --out-ckpt … --out-replay … --out-report …
```

Without `--sft-mix-dir` the trainer takes the fine-tune span from TRAIN only: `TRAIN[200,000,000 .. 250,000,000)` (`main.rs:1980-1989`, the `None` arm). That is the ORDER's "50M SFT stage drawn from TRAIN only; no told-fact slice". The run script is `podrun.sh` in this folder; its config fields are hashed per run in the report JSON (`config` block) and compared across arms in REPORT.

Inputs are the eleven files `claude-448` pins by SHA-256 inside the trainer (seven proto2 corpus files, `heldout.u16`, `tokenizer.json`, the two `m2-fresh256` files). No `dev-test` file is copied to the pod; the trainer refuses any split but `dev-tune` (`main.rs:466`).

### Exact token ranges each stage reads (every arm, every seed)
Offsets are into proto2 `train.tokens.u16` (sha256 `ca3d57b6…`), end-exclusive. Each stage takes the complete BOS-delimited dialogues that start at or after the stage's first BOS and end at or before its bound (`main.rs:1953-1962` and `296-327`); dialogues shorter than 2 tokens are skipped. The ranges do not depend on the seed or the arm. The seed changes only the order of dialogues inside a stage and their packing into the 170 streams.

| stage | nominal span | first token read | end (exclusive) | BOS-started records in range | records used (`c0` report) |
|---|---|---|---|---|---|
| TRAIN stage 1 | [0, 100,000,000) | 3 | 99,997,013 | 70,359 | 70,333 |
| TRAIN stage 2 | [100,000,000, 200,000,000) | 100,002,343 | 199,998,388 | 71,328 | 71,328 |
| SFT (TRAIN only) | [200,000,000, 250,000,000) | 200,004,938 | 249,999,801 | 35,008 | — (`c0` mixed in the slice) |

Records used can be lower than records in range because one-token records are skipped. A stage may also leave a short tail of its packed streams unread: `c0` read 99,660,800 tokens in each TRAIN stage (1,145 steps × 170 × 512). The vocabulary table (`sorted`) counts `TRAIN[0, 250,000,000)`, the same in every arm.

**Config hash.** The run command is fixed by `podrun.sh` (sha256 in §6) and its arguments `NAME SK SEED 200000000 2 50000000`. Per run, REPORT gives the sha256 of the report's canonical `config` block with `seed`, `pkm_sub_keys`, `param_count` and the artifact fields removed; that hash must be the same for all nine runs, and the sk16 value is the one a recount should match.

## 3. Per-seed data order is identical across arms
The order of every token a run reads is fixed by `build_carry_streams(tokens, mask, start, end, batch, seq_len, all_non_bos, seed ^ const)` (`main.rs:296-334`): complete BOS-delimited dialogues, shuffled by `splitmix64` from the seed, packed into 170 streams. Its arguments are the TRAIN files, the stage bounds, the batch, the sequence length and the seed. None of them depends on `pkm_sub_keys`, and every stage plan is built before the model is constructed (`main.rs:1960-2035`, model at `2045`). So for one seed the three arms read the same tokens in the same order. Each run's report records `dialogues_in_stage`, `supervised_targets` and `tokens_seen` per stage; REPORT checks that they are equal across the three arms of each seed, as an observable consequence.

## 4. Stage-1 snapshot
`--stage-ckpt-dir` saves `stage1.uorbfy04` (after TRAIN stage 1, 100M tokens), `stage2.uorbfy04` and `stage3.uorbfy04` (the `c0` run dir holds all three). The under-training check scores `stage1` and the final model with the same scorer.

## 5. Fixed values
- **Top-K:** `PKM_TOP_K = 4` slots read per head per token (`butterfly_rotor.rs:40`), the same in every arm. With 8 heads that is 32 of 2,048 / 8,192 / 32,768 slots per layer: 15.6‰, 3.9‰, 0.98‰.
- **Seeds:** `20261128` (`c0`'s), `20261205`, `20261206`. The same three in every arm. Run order, seed by seed across arms: `s20261128` sk16, sk32, sk64; then `s20261205` sk16, sk32, sk64; then `s20261206` the same. A crashed run is rerun once with the same seed.
- **Parameter counts** (printed by the trainer at stage 0 of the timing runs, §6):

  | arm | sub-keys | slots per head | PKM params (red team) | total params (trainer, stage 0) | artifact bytes |
  |---|---|---|---|---|---|
  | sk16 | 16 | 256 | 1,671,168 | 10,863,104 | 21,734,468 |
  | sk32 | 32 | 1,024 | 6,488,064 | 15,680,000 | 31,368,260 |
  | sk64 | 64 | 4,096 | 25,559,040 | 34,750,976 | 69,510,212 |

  The totals the trainer prints equal the red team's; the trunk is the same 9,191,936 in every arm (total minus PKM), so the trunk count does not depend on sub-keys. All three arms build and train on the 24 GB card, so `sk64` is the third arm and there are three sizes.
- **Scorer:** the claude-500 `q0` binary, sha256 `fa0f32b46e8b93175e69bdefe217b5259631c584f3d0f1a90aa30b2cf32d2ee4`, unchanged, on Wick CPU (4 pinned cores, nice 10, TMPDIR on `/mnt/plexpool`). Per model: `scale` on the last 64 records of the R* TRAIN slice picks k before any DEV-tune number; `v4` at that k and at k = 0; `tally` on DEV-tune all and novel with the Q0 bootstrap (1,000 resamples, splitmix64 seed 4390). Pre-gate: floor under 1‰ and exact 2^48 unit, else "no result" for that run.
- **Slot usage:** `slots/` in this folder. For the final model of each run, the fraction of PKM slots whose value row gets a non-zero integer gradient from the trainer's own backward pass (`accumulate_sequence_grad`) over the first 64 DEV-tune records. A slot picked with a weight that rounds to zero is not counted, so this is a lower bound on slots selected. It reads model files only and refuses any token file not named `dev-tune*`.
- **Decode tokens per second:** the trainer's `bench-cpu --ckpt <final>` (`step`-parity-checked `ButterflyV4Prepared` greedy decode, context 2,048, 128 generated, 7 runs), all nine on Wick with the same flags.
- **Peak memory:** GPU memory sampled every 5 s by `nvidia-smi` during the run (`PEAK_GPU_MIB` line); host memory is not the limiter.

## 6. Compute, timings and the projection
- **Machine.** Pool pod `vast-64285608`: 1 x RTX 4090 (24,564 MiB), 128 cores, $0.8926/h, leased as `claude-c505` from 22:37Z on 5 Dec (the pool lease `claude/gpu-pool-1205` was idle). Wick's RTX 4090 is not used: `claude-506` trains on it. A Wick timing run started by mistake beside `c506` at 23:18Z was stopped by me within a minute (my own pid) and is not used.
- **Build on the pod:** `butterfly-v4` sha256 `3c1c66f5a53c0658d9e9534ee2ef8817828b1660245b8abd254f5d0851867b62`, cubin `butterfly_kernels_v4.sm_89.cubin` sha256 `1fa194441bb1fff05539526ca60db7fe7cc23bd92848d965b65047a311bfa6bc`, nvcc 12.8; host tests 5 passed; `finite` GPU-vs-CPU parity: 0 diffs over 40 runs. Inputs: the eleven files hash to the trainer's pins (checked with `sha256sum` on the pod); no `dev-test` file is on the pod.
- **2M-token timings** (`podrun.sh t-skN N 20261128 2000000 1 0`: one TRAIN stage of 20 steps, 1,740,800 tokens; every arm read 1,595 dialogues and 1,739,382 supervised targets, the same in each, as §3 predicts):

  | arm | train tok/s | stage wall (s) | run wall incl. evals (s) | peak GPU MiB |
  |---|---|---|---|---|
  | sk16 | 7,371 | 236 | 517 | 8,078 |
  | sk32 | 6,844 | 254 | 575 | 16,471 |
  | sk64 | 3,241 | 537 | 906 | 17,443 |

  The 4090 is about 2.5x slower than `c0`'s RTX 5090 (18,516 tok/s for sk16). The 20-step rate includes the start of training; `c0`'s rate at step 100 was within 1.2% of its final rate, so it is taken as the steady rate.
- **Projection** (250M tokens per run; evaluation overhead taken as three times the timing run's): sk16 9.65 h, sk32 10.42 h, sk64 21.74 h; 41.8 h per seed, **125.4 h for the nine runs, $111.9** at $0.8926/h, plus about $1.2 spent before the first run: **about $113, under the 150 USD stop.** Wall clock on one GPU: about 5.2 days, ending about 11 Dec 05:00Z.
- **Stops.** 150 USD actual is 168 pod-hours from 22:37Z 5 Dec, that is 12 Dec 22:37Z; the queue is stopped and reported before that whatever its state. A completion watcher follows every run; the queue renews the lease to now + 2 h every 20 minutes, so the lease lapses within 2 h if the queue dies and the pod's reaper deletes the pod 20 idle minutes after that.
- **Scripts:** `podrun.sh` sha256 `7e0114eedaffdaef58221f21aa99421fe2c6d9f035d4e7edabb101694e99c6dc`, `queue.sh` sha256 `03acb2936d0b541fe2a060ad72a1a14d17999fb7146973b1fbebebd9ff8526e2` (this folder).

## 6a. Amendment, 6 Dec 2026 01:20Z: compute and build only (before any full-run number)
Made on the coordinator's 23:51Z decisions (a 5-day wall clock is refused; add Vast pods per seed; adopt the E10 speed-up only after a same-seed identity check; no E11). Nothing about the recipe, the arms, the seeds, the scorer or the decision rule changes.

**Build.** E10 (commit `74f123d86`, a per-step Givens beta table, #4553) exists only in the `claude-485` trainer, not in `claude-454`. All nine runs therefore use `docs/loop/tasks/end-to-end-integration/claude-485/butterfly-v4/` at `origin/main` `6558b607a89a6ef36ad7a31d1875eaabf6727d25`, with exactly the §2 command and no attention layers (`attn_layers=[]`, no exit head). That trainer has no `--lookback` flag and ignores it; its report's `config` block lacks `lookback` and `sft_mix` and adds `exit_head`, `kv_trunk_grad`, `max_steps`, `smoke`. The §2 config hash is therefore taken over this trainer's `config` block and compared across the nine runs only.

| pod | card | binary sha256 | cubin sha256 | tests | finite parity |
|---|---|---|---|---|---|
| `vast-64285608` | RTX 4090 (sm_89) | `f9782e7dd50ab6348bae5d767ff150b612039214b60c05cb9f3a683b408ccdee` | `080c81ccbeb1157856a7c01f88d49f6619acaac5120e2e5e87b69de7cf5b1769` | 42 passed | 0 diffs |
| `vast-64315298` | 2 x RTX 5090 (sm_120) | `bba3956b12e6ff7b7b4f3d61bda72a2fe0b1d9ded359a991973064352025ef94` | `21dea34464ad9812e4c65f1881d92f8811db8c898cf0a3bb943cdff9b33f96b6` | 42 passed | 0 diffs |

nvcc 12.8 on both; `UOR_NVCC_ARCH=compute_89` / `compute_120`, `CUDA_DISABLE_PTX_JIT=1`. Inputs on the new pod were copied from the pool pod and hash to the same eleven pins; no `dev-test` file is on either pod.

**Identity check (the gate for E10).** Same seed `20261128`, same flags, the pinned `claude-454` build (at `495d91582`, rebuilt for sm_120: binary `41193fd0…`, cubin `bb706f21…`, 23 + 5 tests passed, parity 0 diffs) against the E10 build, on the RTX 5090:

| run | pinned final model sha256 | E10 final model sha256 | step logs |
|---|---|---|---|
| 2M tokens, sk16 | `a7d1517618ba3c98e7b5d4a77a36233571f9d69cb18bce4a4a9146912a2908ba` | the same | identical |
| 2M tokens, sk64 | `b332cc256795af6c99ab0159e92ee7760d48153e99cb8c7348424bcf84918dfc` | the same | identical |
| 2M + 2M TRAIN + 1M SFT, sk16 | stages 1-3 `d0499657…`, `5264644f…`, `a2db901d…` | the same at every stage | identical |

"Identical" means every log line is equal once `tok/s=`, wall seconds, the E10 build's banner line and its `givens_table_stale=0` line are removed; the report JSONs differ only in the config keys named above and wall seconds. The same model hashes come out of the RTX 4090 with the pinned build (§6) and with the E10 build (sk32 `346a41ed20fb1ea2…` as well), so the trained bits do not depend on the card. E10 passed, so it is adopted for all nine runs.

**Discarded run.** The pinned-build run `s20261128-sk16` that the pool queue started at 23:49:37Z was stopped at 00:45Z (my own pids) and moved, unread, to `/workspace/c505/discarded/` on the pool pod. It is not used.

**E10 2M-token timings** (one TRAIN stage of 20 steps, as §6):

| card | arm | train tok/s | stage wall (s) | run wall incl. evals (s) | peak GPU MiB |
|---|---|---|---|---|---|
| RTX 4090 | sk16 | 14,939 | 116 | 359 | 8,272 |
| RTX 4090 | sk32 | 14,463 | 120 | 365 | 8,528 |
| RTX 4090 | sk64 | 14,091 | 124 | 377 | 9,554 |
| RTX 5090 | sk16 | 39,385 | 44 | 339 | 8,372 |
| RTX 5090 | sk64 | 36,515 | 48 | 359 | 9,656 |

The pinned build on the RTX 5090 ran 18,392 (sk16) and 17,731 (sk64) tok/s.

**Pods and runs.** Pool `vast-64285608` (1 x RTX 4090, $0.8926/h): seed `20261128`, all three arms, queue restarted 01:09Z. `vast-64315298` (2 x RTX 5090, $1.04/h, rented 23:54Z 5 Dec): GPU 0 seed `20261205`, GPU 1 seed `20261206`, both from 00:49Z. Each run's card is the card of its seed's pod. That pod's reaper cannot reach the Vast API, so a laptop-side backstop deletes it once lease `claude-c505b` has lapsed and both GPUs have been idle for 20 minutes. The queues renew their pod's lease to now + 2 h every 20 minutes.

**Projection.** The 5090 seeds finish about 07:05Z 6 Dec; the 4090 seed about 16:10Z 6 Dec. Total spend is about $23 ($15.6 for the 4090 from 22:37Z, $7.7 for the 5090), against the 150 USD stop on total actual spend across all pods.

**Scripts.** `podrun.sh` v3 (`BIN` overridable as `C505_BIN`, the GPU as `CUDA_GPU`) sha256 `90b23c7fa1c6625334b3307fbe37eabc5b21aa6c39f22d10ea7e925636bb655c`; `queue.sh` v2 (`queue.sh "SEEDS" GPU LEASE`, waits for a run already in progress) sha256 `547e079b290a8793a2cdfb33ad840a1a795762d241e93b927a4304cb582fc708`. The training command is unchanged from §2.

## 6b. Amendment, 6 Dec 2026 01:35Z: one run moved (compute only)
On the coordinator's 01:10Z note: `s20261128-sk64`, not yet started, moves from the pool RTX 4090 to `vast-64315298` GPU 0 (RTX 5090), where it starts when seed `20261205` ends (`late.sh` waits for that queue's `QUEUE_DONE`, then runs `queue.sh "20261128" 0 claude-c505b "64"`). On the pool pod a marker file `runs/s20261128-sk64/train.log` says so and stops that queue from starting the arm; it is not a run. `s20261128-sk16` and `s20261128-sk32` stay on the 4090. The same E10 build and pins are on both pods (§6a), and §6a shows the trained bits do not depend on the card. `queue.sh` v3 adds an optional fourth argument, the arms (default `16 32 64`), sha256 `1a971ab7bc25a988b4e104cb87d18bf62cf8029956a1881ee7e58dfab5f72a98`. Each finished run is copied to Wick (`/mnt/plexpool/uor-r4-archive/c505/models/`) and its model, stage snapshots, report and log are compared by sha256 before a pod is released.

## 7. What is not settled here
Nothing in the ORDER's list is left open. The seed SD, the slope and every branch are read only in REPORT.
