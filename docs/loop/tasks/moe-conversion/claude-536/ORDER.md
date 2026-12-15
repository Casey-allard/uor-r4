# claude-536: convert an open mixture-of-experts model to a served ternary integer artifact

Lab: claude. Rung: 1. The converted model must first pass the synthetic mechanism tests. Toward a working model, the unit inherits pretrained knowledge instead of training it from scratch. References #2028.

## Owner approval (verbatim, with time)

The lab's proposal, in the Claude project chat on 8 Dec 2026: "Do you approve building the served model from a converted open mixture-of-experts model (Qwen3-30B-A3B class, about 90 tok/s on your M1)? Or do you want to keep everything trained from scratch?"

Casey (owner), about `2026-12-08T16:55Z`, verbatim: "yes go with your suggestion"

Earlier in the same exchange, verbatim: "convert directly seems faster, can we successfully convert this to our format where it will still serve at the rate we are currently seeing serving? 200k tokens/s?" The lab's answer had three parts:
- 200k tok/s is the M1 D11 model's scoring rate on an RTX 5090: 183,206 and 181,086 tok/s (`docs/labs/m1-close-saved-model/README.md`).
- That model's laptop decode is about 11k tok/s.
- Memory bandwidth bounds a converted model: about 90 tok/s on the M1 with 3B active ternary parameters.

[claude]'s reading, not the owner's words:
1. The served model may be built from the pretrained weights of an open MoE transformer, converted to ternary weights and integer serving. This is the D97 path (CHARTER §3.14: "a model trained in float and rounded to ternary or integer weights, served under the unchanged serving rules").
2. Nothing in §3.2, §3.3 or §3.6 changes for the served artifact. Every softmax, SiLU, sigmoid, softplus and exp in the base model must be replaced by an integer-servable form before a result counts.
3. The 380m Hopf-MoE run on wick continues; this unit does not stop it.

## Base model

`Qwen/Qwen3.6-35B-A3B`: Apache-2.0, 71.9 GB of bf16 safetensors, 35.95B parameters including the vision tower. Its text config:

| Part | Value |
|---|---|
| Layers | 40, hidden size 2048 |
| Experts | 256, of which 8 are routed per token, plus one shared expert; intermediate size 512 |
| Attention | 30 Gated DeltaNet linear-attention layers and 10 full softmax-attention layers (every fourth) |
| Heads | GQA, 16 query and 2 key/value heads of size 256 |
| Vocabulary | 248,320, with untied embeddings |
| Activation | `hidden_act` silu |

`Qwen/Qwen4-35B-A3B` (5 Dec 2026) has the same text shape but 56.8B safetensors parameters. It can be swapped in later, once its extra weights are understood.

Why this base:
- About 3B active parameters give a bandwidth ceiling of about 90 tok/s decode on the owner's M1: 68 GB/s ÷ about 0.7 GB of active ternary weights per token.
- About 7.5 GB of ternary weights fits the M1's 16 GB.
- Three quarters of its attention is already linear, with no softmax.

## Published basis

- **Ternary conversion of a pretrained model keeps most of its quality.** PrismML's Ternary Bonsai 2.5 27B is ternary from a Qwen base, at 1.76 bits/weight. It averages 82.12 against the FP16 base's 84.32 across five categories, and 77.2 against 77.7 on agentic tool use (model card, `prism-ml/Ternary-Bonsai-2.5-27B-GGUF`).
- **Replacing attention can be repaired by a short distillation.** Published work replaces a pretrained transformer's attention with a cheaper form and repairs it this way (linearized-attention and Mamba-in-the-Llama conversions).
- **The open risk.** No published work replaces SiLU, DeltaNet's sigmoid-gated decay and softmax routing all at once with integer forms. That is this unit's open risk.

## Stages and pre-registered gates

**Stage 0: one-block feasibility, minutes to hours on one rented GPU.**

Take one full-attention block and one DeltaNet block of the base. In each, replace every banned operation with an integer-servable form:

| Banned operation | Replacement |
|---|---|
| Softmax attention | Tsallis/entmax rows, as in `uor-r4-hopf-train` |
| Router softmax | Top-8 with sparsemax weights |
| SiLU | A fixed-point piecewise form |
| DeltaNet's sigmoid and softplus gates | Fixed-point piecewise forms |

Then round the weights to ternary with per-group scales, and repair each block by local distillation against the original block's output on real hidden states.

- **G0 (can fail):** on 4,096 held-out hidden states, each converted block's residual update has relative L2 error ≤ 0.05 against the original: ‖Δ_conv − Δ_ref‖₂ / ‖Δ_ref‖₂ ≤ 0.05, where Δ = block output − block input. The residual update is used instead of the full output, because the unchanged residual stream would make the full-output error look small. This is the stricter measure, fixed before any data was seen.
- **Reference check, before G0 counts:** the unit's own bf16-weight reference forward of all 40 layers must reach a mean next-token cross-entropy ≤ 3.0 nats on held-out English text. The text is plain Project Gutenberg books: distillation trains on two books and is scored on a third. The base model has likely seen these books. For a check of the implementation that does not matter, since a wrong forward still lands far above the bar. A wrong implementation lands far above it; ln(248,320) ≈ 12.4 is chance.
  - Derivation: if each of 40 blocks adds independent relative error ε, the residual stream drifts by about ε√40 ≈ 6.3ε. At ε = 0.05 that is about 0.3. In the basis, ternary conversions with that much drift still recover after a short end-to-end repair. This derivation is a heuristic, and it is recorded as one.
- **If G0 fails:** the report says which replacement holds the error up, and by how much. If no replacement form passes, the report says direct conversion under §3.2 may not work.

**Stage 1: the whole model, only if G0 passes.** Convert all 40 blocks, repair end to end, and export the served integer artifact.

- **G1 (can fail):** scored on the served integer artifact, MMLU-Redux is at least 90% of the bf16 base's score, measured with the same grader. The grader takes the argmax over choice likelihoods; there is no softmax in it.
- **G2 (can fail, rung 1):** the artifact passes the ladder's synthetic tests, at 64, 512 and 4,096 tokens:
  - copy;
  - induction;
  - multi-query associative recall;
  - paraphrased-key recall.
- **G3 (can fail):** the median M1 laptop decode over 20 runs is at least 50 tok/s.

## Compute

- Wick's GPU holds the live 380m run (17.8 of 24 GB), so stage 0 runs on one rented single-GPU pod through `scripts/pod/uor-pod`.
- The pod stays inside the 4-pod, $8/h cap. A completion watcher is armed, and results are copied off the pod before `down`.
- The stage 0 REPORT estimates stage 1's cost before stage 1 starts.

## Scope

- `docs/loop/tasks/moe-conversion/claude-536/**`
- `PLAN.md`: one row in "Owner directions".
- A new D97 training-only conversion crate, registered the same way as `uor-r4-hopf-train`: root exclude and `D97_TRAINING_ONLY_CRATES`.
