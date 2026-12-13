<!-- freshness: sources=docs/r4-line/README.md checked=55cbc3b24ce158ebc1fe9757ad51332f1aa98308 -->
# Errata to the 13 December thesis and plan

**In one paragraph.** On 12–13 December 2026 a Claude audit wrote *R4 and the UOR programme: a
research thesis*, an inventory of the project from December 2023 to 12 December 2026, for the owner.
The owner's verdict was that it "wasn't all correct, but caught a lot". The thesis read R4 at commit
`7252cc3` (12 Dec 18:24 ET) and this repository at `55cbc3b`. This page lists what in it, and in the R4 end-to-end plan written the same night, is wrong or
out of date by 13 December 2026, each with the evidence that corrects it. Where the thesis made a
recommendation rather than a claim of fact, the recommendation is marked as such: it is not an owner
decision. The thesis itself is not reproduced here; the [R4 line page](README.md) is the current
account.

## Corrections

| # | The thesis said | What is true on 13 Dec | Evidence |
|---|---|---|---|
| E1 | R4's weight quantization "is ternary with no geometry", and R4 "uses none of" the icosian / S³ structure | The owner chose the Hopf S³ → S² × S¹ code (2I icosians: 30 base points × 4 fibre phases, plus gain) on 13 Dec, and R4's rule 4 now requires it. The code exists as tested primitives in Rust, TypeScript and a CUDA straight-through quantizer; it is not yet wired into any file format or trainer. The trained v7/v8 checkpoints store an interim 2-bit bit-plane format. R4 is not a ternary design and should not be described as one | [R4 line, weight-code section](README.md); R4 `ENGINEERING_RULES.md` rule 4 @ `dabab73` |
| E2 | "The clean `Casey-allard/R4` repository training on 12 December" produced the best natively trained integer model | Training ran on wick from a separate working copy on the owner's laptop, not from the GitHub repository. GitHub R4 `main` is the build agent's line; the trainer changes and logs reached GitHub only on 13 Dec, on branch `wick-p0-diag`. The model numbers themselves stand | [wick STATUS @ bcdfcf9](https://github.com/Casey-allard/R4/blob/bcdfcf944c01042d3767dde4dbb10fe67959b0f2/experiments/wick-logs/STATUS.md) |
| E3 | Gate 2E v19 was "running", reported at step 1,000 (2.629 bits per byte) | v19 reached its best validation NLL, 2.7862, at step 4,000 and then collapsed (3.069 at 5,000; 3.201 at 6,000). A paired control to step 7,000 collapsed the same way | same record |
| E4 | Every R4 gate from Gate 1 v2 on was bit-exact "across GPU, x86 and ARM" | True for the trainer's GPU forward, the native CPU server and the saved file. Not true for the browser Studio's v8 path: it diverges from Rust at token 20 on a Rust-written v8 file, and on the trained v19 file its greedy replies fail the contract test in 5 of 5 cases. v9 is bit-identical between Rust and browser, but v9 is untrained | [deep review](records/2026-12-13-deep-review/README.md); wick STATUS |
| E5 | (Plan page, 13 Dec) The v19 break came from in-order batches, no state reset between conversations and no gradient clip, so the fix was turn-aligned batches, warm-up, clipping and an EMA router | The fix as a package failed (P0: best 4.33, worse than the bigram). A six-arm ablation found that turn-aligned batching alone *causes* the blow-up (4.127 against 3.709), clipping at 1.0 costs about 0.19, and the EMA router is neutral at 1,000 steps but its 7,000-step arm also collapses (interim: 2.7881 at step 4,000, 3.0979 at 5,000). In the collapse, the carrier-gradient clamp saturates first, then the gradient norm climbs, then the router collapses; router saturation comes last and does not cause it | wick STATUS, ablation and pair7k logs |
| E6 | (Plan page, 13 Dec, first draft) The 1 GB package holds "about 5B ternary weights" | Withdrawn the same night after the owner's correction that R4 does not use ternary weights. At the Hopf code's measured 3.00 bits per weight (one level), 1 GB holds about 2.7 billion weights; the plan's later figure of about 3.3 billion assumed 2.4 bits per weight, which the code as built does not reach | `weight_codes_ste.cuh` bit-budget comment @ `dabab73` |

## Additions the thesis could not make (after its read)

These landed after `7252cc3`. They are not errors in the thesis, but a reader of the thesis needs them.

- **UORL v9** (12–13 Dec): a forward pass with a Kuramoto clock, integer sparsemax, a 64-frame
  Cl⁺(0,6) table and three coupled S³ rotors. Untrained. The Cl(0,6) table is not closed under its
  own composition (1,872 of 4,096 products fall outside it; associativity fails in 123,760 of
  262,144 triples), while the C++ maths check that passes builds a different, correct table
  ([closure record](records/2026-12-13-deep-review/evidence/cl06_check.out)).
- **The Hopf code's first quality numbers** are on random matrices only (one-level Hopf 11.6 dB at
  3.00 bits per weight; bit-planes 7.3 dB at 2.25). The trained bake-off has not run.
- **Debug-mode test failures** in R4's core (an overflowing seed multiply at `model.rs:587`) were
  fixed in `dabab73`; at that commit `cargo test -p uor-r4-core` passes 27 of 27 in debug (measurement, rerun for this page on 13 Dec).

## Thesis claims re-checked and still standing on 13 Dec

- **`w_rotor` is never trained.** Still true on both R4 `main` (`dabab73`) and `wick-p0-diag`
  (`bcdfcf9`): the rotor weights are copied to and from the GPU and read by the kernels, with no
  gradient buffer and no optimizer update in `gate1.rs`. Whether it was meant to train is still the
  owner's open question.
- **No Cayley–Dickson read exists** in R4's code (search at `dabab73`; an AI Studio plan document records one as tried and dropped).
- **The 4,096-token vocabulary** is unchanged; the sub-1 GB v9 tier declares 32,768 with no
  tokenizer to match.
- **Earlier evidence for icosian weights**: a residual pair matched dense at about 5 bits per weight
  and a single icosian lost badly ([spin-native weights](../mechanisms/spin-weights.md)).

## Recommendations in the thesis that are not decisions

The thesis argued that R4 should be read as "a router of addresses with a learned model doing the
language", and that geometry belongs in the weight code rather than in fixed routing. That is the
audit's reading, not the owner's. The owner's 13 Dec target (on the [R4 line page](README.md#the-goal-r4-is-built-against))
asks for geometry throughout: Hopf weights, Cl(0,6) holonomy, nested S³ harmonics, a geometric
attention with a Kuramoto clock. Three of the thesis's questions to the owner remain open:

1. What "R4 is a prime router" means for the product.
2. Which model and weights become the R4 Studio's, and what exactly merges back here.
3. Whether `w_rotor` was meant to learn, and whether the kept-fibre Hopf test and a shuffled-S³
   control run before the merge.

## Sources

- [The R4 line, 13 Dec 2026](README.md)
- [Deep review of R4 (record)](records/2026-12-13-deep-review/README.md)
- R4 `main` @ [`dabab73`](https://github.com/Casey-allard/R4/tree/dabab73b6ca92757a8ec9a2497b6780d247b86cf) and `wick-p0-diag` @ [`bcdfcf9`](https://github.com/Casey-allard/R4/tree/bcdfcf944c01042d3767dde4dbb10fe67959b0f2)
