# AGENTS.md — UOR-R4 Geometric Language Model

UOR-R4 builds a fast, non-transformer language model that predicts text with geometry and exact memory, served as an integer artifact on ordinary devices. It is pre-alpha: 1 of 8 milestones (M1–M8, issues #2029–#2036) is complete — M1 closed on 30 October 2026 — and no model holds a useful conversation. This page is onboarding for every agent; it summarizes, and never overrides, the charter.

## The goal (owner, 6 Dec 2026) and the ladder (the lab's reading of the owner's request)

Casey's goal, verbatim; only Casey sets it: **"a frontier geometric languagemodel that can run locally on a laptop - THAT IS THE END GOAL / we need a working model first / then we make it frontier"**. A working model answers prompts coherently, runs on a laptop and is built from the project's geometry.

**The active line since 8 Dec 2026 is R4.** Model work now runs in [`Casey-allard/R4`](https://github.com/Casey-allard/R4), to be merged back here by the owner. On 13 Dec 2026 the owner set R4's target, quoted in fragments: "the pure 4d hopf s3 -> s2 * s1 cl(0,6) weights natively trained", structured Lie growth in nested S³ harmonics, "attention should be caley dickson or spiralcore with a kuramoto clock", "serving over 10k tokens/s without exception. It must run in browser", "at the very least deepseek flash4.1 level intelligence", and a package "less than 1gb" served at once from Hugging Face. R4 is not a ternary design: its chosen weight code is the Hopf S³ → S² × S¹ code. Status of each piece, dated and pinned to commits: [docs/r4-line/README.md](docs/r4-line/README.md). This changes no rule in the charter.

- **Ladder** (adopted on the owner's 6 Dec request; a recommendation to labs outside the Claude project, CHARTER §5.1): (1) synthetic mechanism tests in minutes (copy, induction, multi-query recall, paraphrased-key recall at 64, 512 and 4,096 tokens); (2) beat count tables on text; (3) answer prompts coherently; (4) recall told facts; (5) scale toward frontier. No unit runs above the lowest unpassed rung; today that is rung 1.
- **Every ORDER names four things or does not run:** its rung; what it closes toward a working model; its published basis with numbers and its derivation (kernel, error and capacity bounds); a pre-registered gate that can fail.
- **Machine-checked, never trust-me:** a claim stands only on a gate, a test, or a Lean proof for mathematics (`formal/check.sh`). No session's confidence is evidence.
- **Honest reporting:** numbers against the bar, failures first, no promises. If every design fails a rung, say the approach may not work.

Details and today's ladder state: [docs/program/OPERATING-MODEL.md](docs/program/OPERATING-MODEL.md).

## Read CHARTER.md first; it is the rules

[CHARTER.md](CHARTER.md) is the single rule book. Where anything else disagrees with it, the charter wins.
Only the owner changes it; changes are logged in [docs/rules/changes.md](docs/rules/changes.md).

## Universal rules (R1 to R6)

Adapted from `uor/template-contract/2` (the `afflom/verdantUI` standard) on 5 Dec 2026. They govern how claims, gates and failures are written. They do not change CHARTER §3, which decides every research question; where they disagree, CHARTER wins. They are not yet byte-bound by a `template.lock`: that needs the `prism-code` tool, which has not been run on this repository.

| Rule | Requirement | Where it is enforced today |
|---|---|---|
| R1 | One source for claims: the declared model is the single source, and `CONFORMANCE.md` is generated from `conformance/ids.toml`, never edited as its own authority. | `cargo xtask check-model` |
| R2 | Claim levels stay distinct: `some-true` (reproduced from an authority), `build` (constructed and validated here), `open` (measured, never asserted). | `conformance/ids.toml` |
| R3 | A capability starts as a registered ID and a behavioral scenario before its implementation; a test name ends in its ID. | `repo-conformance` |
| R4 | Nothing is deferred, stubbed or hidden behind a flag that disables the claimed capability. | CHARTER §4, review |
| R5 | Every public failure is typed and registered, with a rejecting scenario. | `cargo xtask audit-limits` |
| R6 | Shipped outputs use locked production dependencies: no wildcard, path or Git substitute. | `deny.toml` |

**Gate quality.** A gate is evidence only after a planted defect shows it can fail. Record the defect, the failing command, the diagnostic and the restored result next to the gate. Gates that read source must reject skipped, ignored, filtered or stale results.

## Seven things every agent must do or never do

1. **Geometry only.** Every mechanism, training signal and fix comes from the project's geometry (CHARTER §3.1). Since D97, training-only code may also use standard losses (§3.14).
2. **No softmax or squashing.** No softmax, log-softmax, softplus, sigmoid, tanh, GELU or normalized exponential anywhere, including losses, gradients, sampling and renamed or table forms (§3.2). Since D97, training-only code is exempt (§3.14); the served model, its sampling and every panel grader are not.
3. **No matmul.** No dense matrix multiplication or GEMM in the served model, including wrappers and hand loops (§3.3). Since D97, training-only code may use float math, float matmul, straight-through ternary quantization and standard losses, in separately scanned modules that nothing served links (§3.14).
4. **GPU-first research compute.** GPU results qualify training and evaluation by default. Only a named, separately scanned CPU program authorized by the owner (D84) may run CPU training or evaluation as development research; it cannot replace a GPU bar without a later owner decision. Serving the exported integer artifact on client devices remains the product and is allowed (§3.5, §3.6).
5. **One persistent native train/serve space.** Native default: one persistent native geometric state uses one declared integer or fixed-point representation for token addresses, vector coordinates, carry, routes, memory keys and reads, learned state, gradients and optimizer updates; training and serving use the same typed operators; route choices, carry state, read choices, memory addresses and token ids are bit-identical on the same prompt and starting state; the artifact losslessly serializes that state instead of an F32 master model or an export gap; floating point remains reference or diagnostic code only.
   References: §3.7, D85, and `.agents/skills/native-space-cycle/SKILL.md`. Since D97 a float-trained model rounded to ternary or integer weights is a second allowed path, scored on its served integer artifact (§3.14).
6. **Never park; never wait.** Every step is one your lab can finish alone: a GPU or training run, held work included, goes ahead on your own pre-run review, and a bar or other decision on your own decision review, each reading the whole project first and logged for Casey, who can reverse it (§5.1).
7. **Deliver through the full path:** PR → your own fresh-context adversarial exact-head review, in the same session → merge queue → verify on fresh `main` → delete the branch and worktree; other labs audit after the merge (§5.5).

## Lessons the project paid for — the PM's top ten from [LESSONS.md](docs/harness/LESSONS.md), rendered between the markers, never hand-edited

<!-- loop:lessons-top-ten:start -->
<!-- rendered by uor-harness loop render from dd96293762198fdc2ebb1bc168c32ee3403426d4; do not edit -->
- **L-001**: Records drifted out of date ([`L-001.md`](docs/harness/mistakes/L-001.md))
- **L-002**: A retry written into a sealed report root ([`L-002.md`](docs/harness/mistakes/L-002.md))
- **L-003**: A folder was archived while a retained recipe still read it ([`L-003.md`](docs/harness/mistakes/L-003.md))
- **L-004**: A rented machine billed for six idle hours because no watcher was armed ([`L-004.md`](docs/harness/mistakes/L-004.md))
- **L-005**: A pattern kill over cargo/rustc names took another lab's test ([`L-005.md`](docs/harness/mistakes/L-005.md))
- **L-006**: Compute was spent on transformer controls the owner had withdrawn ([`L-006.md`](docs/harness/mistakes/L-006.md))
- **L-007**: A failed measurement cloaked as a mechanism negative; a good reading is not the outcome ([`L-007.md`](docs/harness/mistakes/L-007.md))
- **L-008**: 48 merged PRs and no milestone moved ([`L-008.md`](docs/harness/mistakes/L-008.md))
- **L-009**: Copy or read recalled across a multi-turn conversation when the artifact has no reader ([`L-009.md`](docs/harness/mistakes/L-009.md))
- **L-010**: A memory gain measured with no no-memory control ([`L-010.md`](docs/harness/mistakes/L-010.md))
<!-- loop:lessons-top-ten:end -->

## Where things are, how to work, harness basics

Moved to [docs/start/ONBOARDING.md](docs/start/ONBOARDING.md). Read [docs/BRIEF.md](docs/BRIEF.md) first, then that page, then only your line's card in [docs/cards/](docs/cards/README.md). The one-line version: pick work on the lowest unpassed rung from `PLAN.md`; run `uor-harness status` first; one unit per session with an ORDER and a REPORT; end every session on `uor-harness loop next`.

## Compute

- GPU pods only through `scripts/pod/uor-pod`; Vast.ai is the default and Runpod is the emergency backup; run `uor-pod status` first. The owner-authorized CPU training program in D84 uses the local workstation only for its named, isolated research units.
- At most 4 pods and $8/h across all labs; lease the GPUs you use and never touch another session's GPU, lease or files.
- Never cancel a healthy run because a self-set budget ran out (extend it, renew the lease and note it); save results off the pod before `down`; CPU-only builds and static checks run on the laptop; CUDA kernels are built ahead with nvcc on the pod.

## Owner-only boundaries

- The charter, the technical constraints (§3) and the GPU caps are the owner's to change: propose a change in the owner's queue and go on with other work. Nothing else waits on Casey (§5.1).
- Held work (Training, M2, Stage B) runs when your own pre-run review passes: the whole-project chain, tools and inputs present in the repo or HF store, what a pass and a fail each unlock, the sheet's FIT, a lease inside the caps (§5.10).
- Never post a question and wait for the answer: an unanswered ask becomes your own decision review. End every session on `uor-harness loop next`, never on a wait (§5.10).
- Nothing is deleted: negatives, unique source and other labs' work move byte-identical to `archive/`.
