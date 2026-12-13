<!-- freshness: sources=docs/r4-line/records/2026-12-13-deep-review/README.md checked=55cbc3b24ce158ebc1fe9757ad51332f1aa98308 -->
# The R4 line: where the active work is (13 December 2026)

**In one paragraph.** Since 8 December 2026 the project's active model work has moved out of this
repository into [`Casey-allard/R4`](https://github.com/Casey-allard/R4), a clean Rust + CUDA +
browser codebase. The owner plans to merge R4 (and `Casey-allard/lexlean-r4`) back into
`UOR-Foundation/uor-r4`; until then this repository holds the record up to 12 December and R4 holds
the live line. This page says what R4 is, what is built and trained, what is built but untrained,
and what is still only planned, each claim dated and pinned to a commit. Every status here is as of
**13 December 2026, 18:15 UTC**, read at R4 `main` @ [`dabab73`](https://github.com/Casey-allard/R4/commit/dabab73b6ca92757a8ec9a2497b6780d247b86cf)
and the trainer branch `wick-p0-diag` @ [`bcdfcf9`](https://github.com/Casey-allard/R4/commit/bcdfcf944c01042d3767dde4dbb10fe67959b0f2).
Nothing on this page is a milestone result for M1–M8; those bars belong to this repository's own
record ([ROADMAP](../../ROADMAP.md)).

![Three columns. Trained: UORL v4 Gate 1 files on Hugging Face; UORL v7 Gate 2D v18.1 at 1.5m tier; UORL v8 Gate 2E v19 at 6m tier, best at step 4,000 then collapsed. Built but untrained: UORL v9 forward pass in Rust and browser, bit-identical; Kuramoto clock; integer sparsemax; a 64-frame Cl(0,6) table that is not closed; three coupled S3 rotors with S2 harmonics; the Hopf 2I weight code as Rust, TypeScript and CUDA primitives with no caller; package manifest with SHA-256. Planned or absent: Hopf-coded weights in the file and trainer; a v9 trainer; a trained rotor; nested S3 harmonics and a Lie growth schedule; a Cayley-Dickson read; a 32k tokenizer and a longer window; 10k tokens per second in the browser on trained weights; an under-1 GB package; DeepSeek V4.1 Flash-level ability.](r4-line-status.svg)

*Status of the R4 line on 13 December 2026. A box in the middle column is code that runs and passes
its tests; it has never been trained.*

## The goal R4 is built against

The owner's goal of 6 December, kept in [AGENTS.md](../../AGENTS.md) and [PLAN](../../PLAN.md),
still stands: a working geometric language model first, then frontier. On 13 December the owner
set the concrete target for the R4 line (his words, quoted in fragments from his mandate to the
R4 build agent):

- "the pure 4d hopf s3 -> s2 * s1 cl(0,6) weights natively trained", with "structured lie growth"
  in spherical harmonics: S³ groups nested inside a larger S³;
- "attention should be caley dickson or spiralcore with a kuramoto clock for an extra bit
  calculation for free", and no matmul or softmax;
- "keep the fast serving over 10k tokens/s without exception. It must run in browser";
- "at the very least deepseek flash4.1 level intelligence";
- "a weight package that can be downloaded quickly from hugging face and then served immediately
  with full capability and full knowledge of itself", "less than 1gb for the full model".

On weights the owner was explicit on 13 December: R4 is **not** a ternary design. Its chosen
weight code is the Hopf S³ → S² × S¹ code described below. The trained checkpoints that exist today
still store an interim 2-bit bit-plane format, and this page names it that way.

## Who works where

| Place | What happens there | Pinned state |
|---|---|---|
| R4 `main` | The R4 build agent (Google AI Studio, Gemini) writes the Studio, the browser engine, the Rust core and the UORL file formats, and pushes continuously | [`dabab73`](https://github.com/Casey-allard/R4/commit/dabab73b6ca92757a8ec9a2497b6780d247b86cf), 13 Dec 13:03 ET |
| wick (RTX 4090) | A Claude Code session on the owner's laptop trains over SSH and runs diagnostics | trainer and logs pushed to branch `wick-p0-diag` @ [`bcdfcf9`](https://github.com/Casey-allard/R4/commit/bcdfcf944c01042d3767dde4dbb10fe67959b0f2), 13 Dec 13:12 ET; checkpoints stay on wick |
| Hugging Face | Hosted native files and the Studio's quantized transformer lanes | newest native file seen on 13 Dec: `caseyallard/uor-r4-native-gate1-v12` (UORL v4) |
| this repository | The record to 12 December, the charter, the milestone bars; the merge target | `main` @ `55cbc3b` |

Until 13 December the wick trainer changes lived only in a working copy on the owner's laptop, so
the GitHub repository and the training machine could not see each other's code. The
`wick-p0-diag` branch closes that gap for the trainer; it has not yet been merged into R4 `main`.

## The architecture by file version

Every R4 model is one `.uor-lut` file whose format version (UORL vN) names the architecture. All
activations are integers; serving uses no floating point.
[Record: R4 core README](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/README.md) ·
[engineering rules](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/ENGINEERING_RULES.md).

| Version | Dates | What it added | Trained? |
|---|---|---|---|
| UORL v2–v4 (Gate 0–1) | 11–12 Dec | Integer carrier, per-block S³ state and Hopf point, 25 S² harmonic values per head, 120 experts top-2, exact object store; v4 SplitMix64 init and exact RMSNorm | Yes. Gate 1 files on Hugging Face (gate1-v12, UORL v4) |
| UORL v5–v6 | 12 Dec | Per R4's commit messages: hyperspherical residuals (v5), integer-gated delta-rule Hopf associative memory (v6) | Superseded by v7 the same day |
| UORL v7 (Gate 2D, "v18.1") | 12 Dec | Bounded-shift delta rule; 1.5m tier | **Yes**: val NLL 2.7808 at 16k steps, GPU = CPU = disk bit-exact ([wick STATUS](https://github.com/Casey-allard/R4/blob/bcdfcf944c01042d3767dde4dbb10fe67959b0f2/experiments/wick-logs/STATUS.md)) |
| UORL v8 (Gate 2E, "v19") | 12 Dec | Learned value projection, learned content router; 6m tier | **Yes**, then collapsed: best val NLL 2.7862 at step 4,000 (same record) |
| UORL v9 | 12–13 Dec | One file with embedded tokenizer and SHA-256 manifest; Kuramoto clock; integer Epanechnikov sparsemax; a 64-frame Cl⁺(0,6) table; three coupled S³ rotors; a sub-1 GB tier | **No.** Forward pass only, random weights; no trainer writes v9 |
| UORL v10 (Hopf weight code) | planned | Linear projections stored in the Hopf 2I code | Not built |

The v7 and v8 projection matrices (and v9's) are stored as 2-bit bit-plane codes with a row scale
(`TernaryBitPlaneMatrix`, [`v9.rs:661`](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/crates/uor-r4-core/src/v9.rs#L661)).
That is the interim format the Hopf code is meant to replace.

## The Hopf S³ → S² × S¹ weight code

**The design (owner's decision, 13 December).** Each group of four weights is one unit quaternion
on S³, stored as one of the 120 elements of the binary icosahedral group 2I: a base point on S²
(one of 30 icosidodecahedron vertices) times a fibre phase on S¹ (one of four, 90° apart), with a
log-scale gain; sensitive layers add a second, residual level. Serving reads a 120-entry table of
golden-integer Z[φ] values and adds, with no multiply. Engineering rule 4 was amended on 13 December
to require this code instead of bit-plane popcount
([rule 4](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/ENGINEERING_RULES.md)).

**What exists at `dabab73`.**

| Part | State | Where |
|---|---|---|
| Codebook, nearest-icosian quantizer, add-only Z[φ] dot product (Rust) | Built and tested; an exhaustive-search test added in `dabab73` | [`weight_codes.rs`](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/crates/uor-r4-core/src/weight_codes.rs) |
| Same in the browser engine (TypeScript) | Built and tested | [`geometricWeightCodes.ts`](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/src/engine/geometricWeightCodes.ts) |
| CUDA straight-through quantizer for training, group-64 scales | Built in `dabab73` (`hopf2i_ste_quantize_group64`) | [`weight_codes_ste.cuh`](https://github.com/Casey-allard/R4/blob/dabab73b6ca92757a8ec9a2497b6780d247b86cf/uor-r4-native/crates/uor-r4-cuda-train/cuda/weight_codes_ste.cuh) |
| An E8 240-root code, kept as a rival | Built (Rust, TS, CUDA) | same files |
| Use by v9, the file format, serving or the trainer | **None.** No `.cu` trainer includes the header; nothing outside the module calls the Rust code; there is no v10 tensor type | measurement: `grep` at `dabab73` |
| Trained Hopf-coded weights | **None** | |

**Bit budget, as the code counts it.** With one 16-bit scale per 64 weights and a 4-bit gain per
block, one-level Hopf 2I costs **3.00 bits per weight** and two-level 4.75; one-level E8 costs 1.75
and two-level 2.75 (`weight_codes_ste.cuh`, header comment). At 3.00 bits per weight, 1 GB holds
about 2.7 billion Hopf-coded weights.

**Quality so far (measurement, random matrices only).** On 64 × 256 random Gaussian matrices the
weight-reconstruction SQNR was 7.3 dB for bit-planes at 2.25 bits per weight, 11.1 dB for two-level
E8 at 2.75, 11.6 dB for one-level Hopf at 3.00 and 14.0 dB for two-level Hopf at 4.75
([deep review, dd958c2 update](records/2026-12-13-deep-review/README.md)). This says nothing yet
about trained weights or model loss. The 1,000-step code bake-off on wick (bit-plane v19 against
two-level E8 and one-level Hopf) is registered and has not run.

**Earlier evidence in this repository.** On 11 October 2026 a residual *pair* of icosians with a
2-bit mantissa reached 1.5148 bits per byte, not distinguishable from a dense model with the same
total parameters; a *single*-icosian snap lost badly. The line stopped because the run used a dense
Hamilton-block multiplication the rules then banned, not because of its result
([spin-native weights](../mechanisms/spin-weights.md)). R4's one-level Hopf code is a single icosian
per block, so that earlier negative applies to it until the bake-off says otherwise
(**hypothesis**); the two-level code is the closer match to the positive result.

## Mandate, piece by piece

| Piece of the 13 Dec target | Status on 13 Dec | Evidence |
|---|---|---|
| Hopf S³ → S² × S¹ weights, natively trained | Code primitives built; not wired; nothing trained | section above |
| Cl(0,6) holonomy | A 64-frame table is built into v9 and the browser engine and is untrained. It is **not a group**: the frames chosen generate 128 elements, 1,872 of 4,096 products fall outside the 64 and are snapped to a nearest frame, and associativity fails in 123,760 of 262,144 triples. v9's own test checks inverses and non-commutativity, not closure. `v9.rs` is unchanged since this was measured | [closure script and output](records/2026-12-13-deep-review/evidence/cl06_check.out); `v9.rs:106-237` |
| Nested S³ with structured Lie growth | Stub. Three quaternion rotors coupled by fixed blends; S² harmonics per base point; the fibre only scales amplitude; growth is a fixed header setting | deep review, `v9.rs:454-508` |
| Trained rotor | Open. `w_rotor` is read by the forward and backward kernels but has no gradient or optimizer update in either trainer (`main` and `wick-p0-diag`) | measurement: `gate1.rs` at both commits |
| Kuramoto clock, "extra bit for free" | Built in v9 (integer phases, octave frequencies, the sign bit enters scores as ±2048); untrained | `v9.rs:325-391`, `:1091` |
| Cayley–Dickson or SpiralCore attention | No Cayley–Dickson read in R4's code (an AI Studio plan document records an earlier Cayley–Dickson attention as tried and dropped); v9 attention is integer sparsemax over a 64-slot window per block | measurement: `grep` of R4's code at `dabab73`; `v9.rs:40` |
| No matmul, no softmax | Serving: no float matmul and no softmax (integer multiply-accumulates remain in attention dots and rotor projections). Training: the v19 trainer uses softmax cross-entropy, as CHARTER §3.14 (D97) allows for training-only code | deep review |
| Over 10k tokens/s in the browser | Not met at current shapes. Random-weight v9 measured 132 tok/s in the browser engine (one thread, Bun) at the 6m shape; the sub-1 GB tier reads about 55 MB of weights per token. v8 6m measured 4.6–6k tok/s natively on wick | deep review |
| DeepSeek V4.1 Flash-level ability | Not met. The best trained line does not yet answer chat prompts; 4,096-token vocabulary; 64-token attention window in v9 | wick logs; deep review |
| Under 1 GB on Hugging Face, served at once | The v9 single-file format, Hugging Face streaming and an IndexedDB cache exist; no trained v9 file exists to publish | deep review |
| Full self-knowledge | Not met; the built-in self-description text is used only by tests and states figures that are not yet true | deep review |

## Training on wick: what the logs show

All results below are measurements from the logs on `wick-p0-diag`
([STATUS](https://github.com/Casey-allard/R4/blob/bcdfcf944c01042d3767dde4dbb10fe67959b0f2/experiments/wick-logs/STATUS.md)).
Validation NLL is in nats per token on the `clean_direct` corpus; lower is better.

| Run | Result |
|---|---|
| Gate 2D v18.1 (UORL v7, 1.5m) | Val NLL 2.7808 at 16k steps, an estimated **2.160 bits per byte against the bigram's 3.117**, top-1 42.35% against the bigram's 21.01% ([log](https://github.com/Casey-allard/R4/blob/bcdfcf944c01042d3767dde4dbb10fe67959b0f2/experiments/wick-logs/gate-runs/gate2d.log)); GPU = CPU = disk bit-exact. Rung 1 recall is 100% only with the external exact store on; with it off, 0% (the R4 rules record the same). It does not yet answer chat prompts (Rung 3); no chat-panel score is recorded on the branch |
| Gate 2E v19 (UORL v8, 6m, 20k schedule) | Best 2.7862 at step 4,000; 3.0690 at 5,000; 3.2010 at 6,000: **collapsed** |
| P0 (all four fixes on, 16k steps) | **Failed**: best 4.3306 at step 2,000, worse than the bigram; gradient norm grew about 1,000× |
| Six-arm ablation, 1,000 steps | Turn-aligned batching alone causes the blow-up (val 4.127 against base 3.709); the EMA router alone is healthy (3.704); clip 1.0 costs about 0.19 (3.898) |
| Paired v19 control to step 7,000 | **Collapsed.** Order: the carrier-gradient clamp saturates first (from step 3,600), then the gradient norm climbs, then the router collapses (one block sends 38.9% of tokens to one expert at step 4,400), and router saturation comes last |
| Paired `--router-ema` arm (interim) | **Also collapses**: val NLL 2.7881 at step 4,000, then 3.0979 at 5,000; still running to step 7,000 |

The trained v7 and v8 checkpoints are on wick only; none are on GitHub or Hugging Face.

## Serving and the Studio

- **Rust and browser agree on v9.** The same v9 file gives bit-identical 64-token output in native
  Rust and the browser engine (measurement, deep review).
- **The Studio cannot yet run the trained v8 files faithfully.** On a Rust-written v8 file the
  browser's v8 path diverges from Rust at token 20: it parses but does not apply the learned value
  projection, routes by position instead of the learned router, and uses older residual limits and
  speaker signs (deep review, `uorLutLoader.ts`, unchanged since `6a5eaef`).
- **The Studio API's native model is the untrained v9 package**, built from random weights at
  start-up (`server.ts:355`) and now labelled `trained: false` in its manifest.
- **The trainer/Studio contract test fails on the trained v19 file.** Run on wick against
  `v19_control.uor-lut` with Studio `dabab73` (13 Dec): the tokenizer **passes** (all 4,284 held-out
  ids match), the parity checksum **fails**, and greedy replies **fail in 5 of 5 cases**; the first
  token matches, and the Studio diverges at the first or second Assistant-phase token
  ([STATUS](https://github.com/Casey-allard/R4/blob/bcdfcf944c01042d3767dde4dbb10fe67959b0f2/experiments/wick-logs/STATUS.md)).
  The test itself (rule 5) now reads the same 64-byte-header, 16-bit token files the trainer writes.

## What R4 has fixed, by its own account

The R4 engineering rules (13 December) record what went wrong in v14–v19 and set seven rules
against it. Rule 4 is the weight-code rule above (no softmax, `exp()` or dense float matmul when
serving; Hopf-coded projections). The other six: named primitives must run their real equations, receive gradient and carry an ablation
null; every hand-written backward kernel needs a numerical gradient check; recall must pass with the
external exact store switched off (it was 0% with the store off); one package must carry tokenizer,
template and stop rule under a checksum; batches must be clean and turn-aligned with signed eval
receipts; and speed claims must be measured on trained weights. Several of those rules are not yet
met by the code, as the tables above show.

## Merging R4 back into this repository

The owner plans to merge `Casey-allard/R4` and `Casey-allard/lexlean-r4` into
`UOR-Foundation/uor-r4`. No date or merge layout is set. Three things the merge will have to
settle, none decided yet:

1. **Rules.** R4's engineering rules and this repository's [CHARTER](../../CHARTER.md) differ (for
   example, CHARTER §3.14 allows straight-through ternary quantization in training; R4's rule 4 now
   requires the Hopf code). Only the owner changes the charter.
2. **Milestones.** R4 measures progress by gates (Gate 0–2E) and rungs; this repository by M1–M8.
3. **Records.** R4's trained checkpoints and logs live on wick and the `wick-p0-diag` branch.

## Sources

- R4 `main` @ [`dabab73`](https://github.com/Casey-allard/R4/tree/dabab73b6ca92757a8ec9a2497b6780d247b86cf): `uor-r4-native/README.md`, `uor-r4-native/ENGINEERING_RULES.md`, `crates/uor-r4-core/src/{v9.rs,weight_codes.rs,model.rs}`, `crates/uor-r4-cuda-train/{src/gate1.rs,cuda/weight_codes_ste.cuh}`, `src/engine/`, `server.ts`
- R4 `wick-p0-diag` @ [`bcdfcf9`](https://github.com/Casey-allard/R4/tree/bcdfcf944c01042d3767dde4dbb10fe67959b0f2): `experiments/wick-logs/STATUS.md` and the logs beside it
- [The 13 Dec deep review of R4 (record)](records/2026-12-13-deep-review/README.md), at `f8a0db3` and `dd958c2`
- [Errata to the 13 Dec programme thesis](thesis-errata.md)
