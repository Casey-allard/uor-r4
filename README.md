<picture>
  <source srcset="assets/readme-banner.webp" type="image/webp">
  <img src="assets/readme-banner.png" alt="UOR-R4: Geometric language research, UOR Foundation" width="100%">
</picture>

<p align="center">
  <img src="docs/figures/start/hero-how-it-thinks.svg" alt="How UOR-R4 predicts the next word: text is cut into numbered pieces, placed as points on a geometric object, and read by rotating a few neighbours into one frame." width="100%">
</p>

# UOR-R4 · a geometric language model

**Can a laptop predict language by rotating points, following a few addresses and reading exact memory — without softmax or dense matrix multiplication?**

UOR-R4 is an open research project testing whether geometry and exact memory can replace a transformer's run-time machinery in a language model that runs on an ordinary laptop or in a browser. It is **pre-alpha**: one of eight milestones is complete, no model holds a useful conversation, and no product ships.

[![CI](https://github.com/UOR-Foundation/uor-r4/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/UOR-Foundation/uor-r4/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/UOR-Foundation/uor-r4)](LICENSE)
[![Rust 1.97.1](https://img.shields.io/badge/rust-1.97.1-orange?logo=rust)](rust-toolchain.toml)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-yellow)](PLAN.md)
[![Milestones: 1 of 8](https://img.shields.io/badge/milestones-1%2F8-blue)](docs/start/where-we-are.md)
[![Hugging Face](https://img.shields.io/badge/%F0%9F%A4%97-Hugging%20Face-ffcc4d)](https://huggingface.co/caseyallard/uor-r4-m1-model)

[Documentation](docs/README.md) · [Research journal](docs/research/JOURNAL.md) · [Where we are](docs/start/where-we-are.md) · [Studio](https://uor-foundation.github.io/uor-r4/studio/) · [Research book](https://uor-foundation.github.io/uor-r4/)

> **Where the active work is (13 Dec 2026).** Since 8 December the live model line runs in
> [`Casey-allard/R4`](https://github.com/Casey-allard/R4): a Rust + CUDA + browser rebuild whose
> trained models (UORL v7 and v8, on the owner's RTX 4090 machine) beat a bigram on held-out text but do not
> yet hold a conversation, and whose next format, UORL v9, is built but untrained. The owner's Hopf S³ → S² × S¹ weight
> code exists as tested primitives and is planned for v10; no file uses it yet. The owner plans to merge R4 back into this repository. Until then this
> repository is the record to 12 December, and the sections below describe that record. Current
> status, dated and pinned to commits: **[the R4 line](docs/r4-line/README.md)**. Corrections to
> the 13 December thesis: **[errata](docs/r4-line/thesis-errata.md)**.

**Start here:** [Read the active R4 line](docs/r4-line/README.md) for the current research status, or [try the historical M1 next-token predictor](#quick-start) to explore the previously qualified model.

**Contents:** [At a glance](#at-a-glance) · [What this is](#what-this-is) · [Current state](#current-state) · [Quick start](#quick-start) · [How it works](#how-it-works) · [Repository map](#repository-map) · [Contributing](#contributing) · [Citation and license](#citation-and-license) · [Contributors](#contributors)

## At a glance

| | State |
|---|---|
| **Status** | Pre-alpha · **1 of 8 milestones** complete (M1, 30 Oct 2026) |
| **Qualified model** | M1: a saved discrete model exported as two integer artifacts, two seeds, six bars |
| **Active line (since 8 Dec)** | [R4](docs/r4-line/README.md): UORL v7/v8 trained on one RTX 4090; v9 forward pass built, untrained; Hopf weight-code primitives built, not wired |
| **Last uor-r4 model line** | A 44.2 M-parameter dense ternary core on a 941 M-token reasoning corpus (late Nov; superseded) |
| **Best measured backend result** | **5.4984 bits** at 12,288 steps and 256 rivals, against the 86k sheet core's 5.6238 |
| **Best measured geometric stack** | **0.292 bits** behind a matched transformer of the same core size |
| **Serving** | D11 integer tables; int8 dot readout; the ternary core has no integer serving path yet |
| **Open** | Ranking degrades after ~4,096 steps; the D87 count-model comparison; the M2 panel is unused |
| **Products shipped** | None |

The full record — every line, what it showed, what it closed, where it stopped and how it could resume — is the **[research journal](docs/research/JOURNAL.md)**.

## What this is

Chat assistants run on **transformers**: programs that spend much of their effort multiplying very large grids of decimal numbers. UOR-R4 bets that a different toolkit can do the same job more cheaply: geometric rotations, whole-number addresses built from primes, small lookup tables and an exact memory. The goal is a language model that trains quickly and runs on your own laptop or in your browser, computing locally by default. The web Studio alone has an optional mode that sends prompts to an OpenAI-compatible endpoint the user configures; the desktop shell has none.

The project is deliberately narrow about what it claims. A passing check shows code does what it says; it is not a trained capability. A result is labelled **proof**, **measurement** or **hypothesis**, and every claim names the record behind it. Rules are in the [charter](CHARTER.md); the one plan is [PLAN.md](PLAN.md), with rendered [STATE.md](STATE.md).

## Current state

### The qualified model: M1

A saved discrete model, exported as two seeded integer artifacts, predicts the next token better than the two fixed baselines built from its own training text — the unigram table and the previous-token (T2) table.

| Test panel | Saved model, seed 1 / 2 | Unigram | T2 |
|---|---:|---:|---:|
| Development, 14,287 rows | **7,002 / 7,001** | 1,226 | 6,300 |
| Fresh, 14,479 rows | **7,215 / 7,228** | 1,279 | 6,582 |
| Held-out phrasings, 15,953 rows | **7,850 / 7,872** | 1,409 | 7,375 |

The pair matches the reference model exactly on the development panel and decodes at about **10,900 / 10,600 tokens per second on an Apple M1 laptop**.

**What M1 does not show.** Its panels come from templated conversations, and 62.5% of the held-out panel's reference replies appear verbatim in training. M1 shows a model reading new prompt phrasings into known kinds of reply. It does not show new reply kinds or useful conversation. Evidence: [M1 close](docs/labs/m1-close-saved-model/README.md) · [#2029](https://github.com/UOR-Foundation/uor-r4/issues/2029).

### The last model line in this repository (late November)

*Superseded: the late-November backend line below was overtaken by D97 (7 Dec) and the move to [R4](docs/r4-line/README.md) (8 Dec). It is kept as the record.*

The product path is no longer trained on the 86k sheet core. It trains a dense ternary core on a reasoning corpus and reads it out with a dot product rather than a distance.

![Five stages: a 941 M-token reasoning corpus; a 44.2 M-parameter ternary core; an int8 dot readout; export to an integer artifact; serving through uor-chat. Below, the dense core scores 5.4984 bits against the sheet core's 5.6238.](docs/figures/start/backend-line.svg)

*The backend line with its measured numbers. It is the current model path, not a released product.*

- **Corpus:** 940,832,464 tokens, 433,402 rows, 95% of the donor's generated tokens kept against 31% for the answers-only corpus.
- **Model:** 44,219,520 parameters (37,928,064 ternary), width 768, dense feed-forward width 4,096, 256 rivals.
- **Readout:** an int8 dot product with per-row scales (`dp4a`), not a distance.
- **Result:** 5.4984 bits against the sheet core's 5.6238 at 12,288 steps and 256 rivals.
- **Limits:** bits rise after about 4,096 steps under both cores, and the 44 M model has not been trained to a usable state.

[Measured configuration](docs/labs/one-model-end-to-end/HANDOFF-BACKEND.md) · [Measurement record](docs/labs/one-model-end-to-end/BLOCKERS-2026-11-27.md) · [Cross-lab M2 panel](docs/labs/one-model-end-to-end/crosslab-panel/SPEC.md)

### The research record

The **[research journal](docs/research/JOURNAL.md)** is the canonical synthesis: a 20-row top list of every line, the four families in detail, a mechanism map, where the project stopped and why, and eight ranked options for a more correct track. Alongside it: [what the project knows](docs/research/findings.md), [what is still open](docs/research/open-questions.md) and the [mechanism board](docs/mechanisms/README.md).

## Quick start

**In the browser.** Open the [Studio](https://uor-foundation.github.io/uor-r4/studio/), choose **Models**, and load the seed-1 next-token predictor. It is a top-8 next-token predictor, not chat.

**From the command line.** The released seed-1 integer model runs through `uor-chat`:

<details>
<summary>Download the model, verify its hash and predict with the integer engine</summary>

```sh
curl -fL -o seed1.d11 https://huggingface.co/caseyallard/uor-r4-m1-model/resolve/1fec0d4c42d4d5929a0cf08b1a0f17291d1dbc55/t16-frozen-zero-seed1-trunk.d11
printf '%s  %s\n' 04652a3de8e966a23539b04fbd77c7d9872d9f13a541fcb224d48e766e2c147d seed1.d11 | shasum -a 256 -c - && \
  cargo run --locked -p uor-r4-integer --features serving-wasm --bin uor-chat -- \
    --discrete seed1.d11 --prompt-ids 413,2743,3695,372,3704,1651,435 --max-tokens 1 --temperature 0
```

The JSON result contains `"generated_ids": [223]`, the same first token as the browser.
</details>

**Build and test** (no model runs, no GPU):

```sh
cargo check --locked -p uor-r4-discrete --lib
cargo test  --locked -p uor-r4-discrete --lib
cargo run -q --locked -p uor-r4-claim-wording -- .
```

## How it works

Each transformer part gets a geometric or exact replacement that avoids softmax and dense matrix multiplication. Statuses come from the [mechanism board](docs/mechanisms/README.md): **ACTIVE** is on a current model path, **READY** is built and tested but not trained in, **PARKED** means the tested forms failed or broke a rule while the mechanism stays open.

| Transformer part | Geometric replacement | Status |
|---|---|---|
| Embedding table | [Prime-zeta codebook](docs/mechanisms/prime-zeta-codebook.md) and [address cells](docs/mechanisms/address-cells.md) | ACTIVE |
| Attention | [Route](docs/mechanisms/route-read.md), [Flock](docs/mechanisms/flock-read.md) and [Relation](docs/mechanisms/relation-read.md) reads | ACTIVE; effects not isolated |
| Feed-forward | [Hamilton rotation gate](docs/mechanisms/hamilton-gate.md), [SpiralCore/FBS routes](docs/mechanisms/spiralcore-fbs.md), and the dense ternary core on the backend line | ACTIVE; the ternary core is not yet a board row |
| Output and loss | [Admission](docs/mechanisms/admission.md) and a [rank-margin hinge](docs/mechanisms/rank-margin.md) | ACTIVE |
| Learning | [Discrete learning](docs/mechanisms/discrete-learning.md) and gradient training | ACTIVE |
| Integer serving | [D11 integer tables](docs/mechanisms/lut-serving.md) and an int8 dot readout | ACTIVE; the ternary core is not served as integers yet |

The board lists **28 mechanisms: 12 ACTIVE, 5 READY and 11 PARKED**. Part by part: [transformer vs geometry](docs/start/transformer-vs-geometry.md). Position, normalization and the FBS trunk's details are in the [pipeline map](docs/model/pipeline-map.md).

## Repository map

| Path | What it holds |
|---|---|
| `crates/` | The engine: discrete, integer, float training, training data, routers, graph format, harness |
| `web/studio/` | The browser Studio and its Prism frame |
| `docs/` | The research book: start here, model, mechanisms, research, products, lab records |
| `archive/` | Every dated record, byte-identical and indexed by `archive/CATALOG.md` |
| `scripts/` | Run, guard and pod tooling |
| `PLAN.md`, `STATE.md`, `CHARTER.md` | The one plan, its rendered state, and the rules |

## Contributing

UOR-R4 is an open research project and outside contributors are welcome. Start here:

1. Read the one-page [brief](docs/BRIEF.md): the goal, the direction lock and what is live.
2. Pick an issue labelled [`good first issue`](https://github.com/UOR-Foundation/uor-r4/labels/good%20first%20issue) or [`help wanted`](https://github.com/UOR-Foundation/uor-r4/labels/help%20wanted), and comment what you will do. No label or lab tooling is needed.
3. Open a PR against `main` that says `References #N`. A PR from a fork is adopted onto a branch here so the required checks can run; your commits and authorship are kept ([how](docs/contributing/OUTSIDE.md)).

Rules: [CONTRIBUTING.md](CONTRIBUTING.md), the [charter](CHARTER.md) and the [research rules](docs/research/README.md). Every contributor is listed in [CONTRIBUTORS.md](CONTRIBUTORS.md). The registered AI labs work through the loop in [docs/loop](docs/loop/README.md); repository upkeep is described in [docs/ops/STEWARDSHIP.md](docs/ops/STEWARDSHIP.md). Writing conventions are in [docs/STYLE.md](docs/STYLE.md).

## Citation and license

Cite the software with [CITATION.cff](CITATION.cff) (GitHub's "Cite this repository" button reads it). No paper is claimed. [MIT](LICENSE); third-party research and dependencies keep their own licenses.

## Contributors

UOR-R4 is built by an owner, a group of advisors and outside contributors, and several AI research
labs working under the owner's direction. **Everyone, with their GitHub and LinkedIn links, is in
[CONTRIBUTORS.md](CONTRIBUTORS.md).**

Owner and principal investigator: **Casey Allard**. Research labs: Antigravity, Claude, Codex,
DeepSeek and Kimi (the registry is [docs/harness/labs.json](docs/harness/labs.json)).
