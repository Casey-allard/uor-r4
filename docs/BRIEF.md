# UOR-R4 brief

Every session reads this first, then only the card for its line in [docs/cards/](cards/README.md). It summarizes; CHARTER wins, then AGENTS, PLAN, DECISIONS, milestones.json. Status as of 5 Dec 2026, assembled by hand from PLAN, DECISIONS and the owner's directions. STATE.md and milestones.json stay the authority for numbers; if they disagree with this page, they win and this page is stale. Owner decisions are indexed in [docs/decisions/](decisions/README.md).

## Goal
Owner, 6 Dec 2026, verbatim (only Casey sets it): "a frontier geometric languagemodel that can run locally on a laptop - THAT IS THE END GOAL / we need a working model first / then we make it frontier". A working model answers prompts coherently, runs on a laptop and is built from the project's geometry; none does yet. Pre-alpha: 1 of 8 milestones (M1) complete.

**The active line since 8 Dec 2026 is R4.** Model work now runs in [`Casey-allard/R4`](https://github.com/Casey-allard/R4), to be merged back here by the owner. On 13 Dec 2026 the owner set R4's target, quoted in fragments: "the pure 4d hopf s3 -> s2 * s1 cl(0,6) weights natively trained", structured Lie growth in nested S³ harmonics, "attention should be caley dickson or spiralcore with a kuramoto clock", "serving over 10k tokens/s without exception. It must run in browser", "at the very least deepseek flash4.1 level intelligence", and a package "less than 1gb" served at once from Hugging Face. R4 is not a ternary design: its chosen weight code is the Hopf S³ → S² × S¹ code. Status of each piece, dated and pinned to commits: [docs/r4-line/README.md](r4-line/README.md). This changes no rule in the charter. The sections below, dated 5–6 Dec, describe this repository before the move.

## The ladder (6 Dec 2026; state in [program/OPERATING-MODEL.md](program/OPERATING-MODEL.md))
(1) synthetic mechanism tests in minutes, (2) beat count tables on text, (3) answer prompts coherently, (4) recall told facts, (5) scale toward frontier. No unit runs above the lowest unpassed rung: **rung 1 today**, so no corpus training. Sections below dated 5 Dec describe lines that are paused or archived under this rule.

## Direction lock (Casey's words win over written acceptance text)
- "USE GEOMETRY. THAT IS THE END OF IT." Every mechanism, training signal and fix comes from the project's geometry. Since D97, training-only code may also use standard losses.
- The served model: no softmax, no dense MLP (the geometric Hamilton-gate FF is fine), no matmul/GEMM. Since D97 (7 Dec 2026) training may use float math, float matmul, straight-through ternary quantization and standard losses; nothing served may link that code (CHARTER §3.14).
- D94 (30 Nov) amends §3.3: bounded integer dot products are allowed in routing, in-context KV reads and hierarchical heads. Tensor-core/MMA stays banned.
- D85: one native integer state; training and serving use the same operators and replay bit-identically. D97 allows the float-trained, ternary-rounded path beside it.
- GPU first; headline metric is tokens per second. CPU numbers never stand in for a GPU milestone.
- No neural comparators (D28). Do not propose a transformer baseline to "check" the geometry.

## Live numbers
| Milestone | State | Number |
|---|---|---|
| M1 language base | complete 30 Oct (D83) | 6/6 bars; M1 decode about 10.9k tok/s. Not chat: 62.5% of reference replies are verbatim TRAIN |
| M2 grounded reply | in progress | registered bar 52/128 complete, distinct fresh pairs on the blind panel (milestones.json's headline counts dev replies, target 256/512). Best blind reads: 51/128 (claude-469), 21/128 (claude-484) |
| M3 durable memory | in progress | |
| M4 to M6, M8 | not started | |
| M7 distribution (Studio, WASM) | in progress | Butterfly V4 c0 runs in the Studio, parity 128/128 with uor-chat; short stock replies, 0/256 told-fact recall |

## One active line per lab
| Lab | Active line | Open question |
|---|---|---|
| claude | Path A: in-trunk integer sparsemax attention on UORBFY04 (Stage 1 merged #4477; Stage 2 sheet merged #4486; owner approved launching Stage 2 on 5 Dec 01:14Z, no result yet) | does a pretrained attention trunk separate job from home at "Assistant:"? |
| codex / ncq | NCQ-001S on the frozen UORBFY04 checkpoint, S46 merged (#4444); S47 to AR-019a, about 33 stacked PRs, unmerged | why a held fact does not become a generated answer (first-fact bias, sparsemax support barrier, coarse head) |
| antigravity | M1 close, serving parity | |
| deepseek | M4 serving | |
| kimi | (not confirmed in project memory) | |

(Each lab confirms its own row. Blank cells are unconfirmed, not empty.)

## Hard stops in force
- D94 freeze: no rented pods and no full-corpus run until Gate 0 passes. Gate 0 (claude-457) and 0b (claude-458) failed; freeze pending owner.
- D92/D93: no lab opens a separate question-reader unit.
- D87 donor corpus (about 1.01B DeepSeek tokens, not replayable) is never deleted, moved or recompressed.
- Pods: Vast.ai only, max 4 pods and $8/h across labs, watcher armed. DEV-test panel stays sealed.
- Nothing is deleted: negatives and other labs' work move byte-identical to `archive/`.

## How to work (five lines)
1. `uor-harness status`. Read this brief, then your line's card.
2. Each ORDER names its rung, what it closes toward a working model, its published basis and derivation, and a pre-registered gate that can fail, or it does not run. A claim stands only on a machine check (gate, test, or Lean proof in `formal/`). Three merged PRs with no headline change: stop and write the pivot (L-008).
3. ORDER, then REPORT with negatives first. Record one row in the line's notebook.
4. PR, your own fresh-context exact-head review, merge queue, verify on fresh main, delete branch.
5. Before any push, origin must be UOR-Foundation/uor-r4.
