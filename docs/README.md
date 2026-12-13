<!-- freshness: sources=crates/uor-r4-discrete,crates/uor-r4-discrete/README.md,crates/uor-r4-integer,crates/uor-r4-integer/README.md checked=779cafc7741e36b456739db354a63a43a55c0ca2 -->
# UOR-R4 documentation

**Can geometry and exact memory support a language model on an ordinary laptop?** UOR-R4 is an open research project testing that question. It is pre-alpha: one of eight milestones is complete, no model holds a useful conversation, and no product ships.

[Five-minute explanation](start/what-is-uor-r4.md) · [Where we are](start/where-we-are.md) · [The research journal](research/JOURNAL.md) · [Repository front page](../README.md) · [Studio](https://uor-foundation.github.io/uor-r4/studio/)

## Current state

| | State |
|---|---|
| **Milestones** | **1 of 8** complete (M1, 30 Oct 2026) |
| **Qualified model** | M1 discrete pair, two integer artifacts, two seeds, six bars |
| **Active line (since 8 Dec)** | [R4](r4-line/README.md), in `Casey-allard/R4`: UORL v7/v8 trained; v9 forward pass built, untrained; Hopf weight-code primitives built, not wired; to merge back here |
| **Last uor-r4 model line** | 44.2 M-parameter dense ternary core on a 941 M-token reasoning corpus (late Nov; superseded) |
| **Best measured backend** | **5.4984 bits** at 12,288 steps and 256 rivals, against the 86k sheet core's 5.6238 |
| **Best measured geometric stack** | **0.292 bits** behind a matched transformer of the same core size |
| **Open** | Ranking degrades after ~4,096 steps; the D87 count-model comparison; the M2 panel is unused |
| **Products shipped** | None |

**The active work is in R4.** Since 8 December 2026 the live model line runs in [`Casey-allard/R4`](https://github.com/Casey-allard/R4); this book is the record to 12 December. Start with [the R4 line](r4-line/README.md) for today's status, and the [errata](r4-line/thesis-errata.md) for corrections to the 13 December thesis.

**The canonical synthesis is the [research journal](research/JOURNAL.md):** every line, what it showed, what it closed, where it stopped and how it could resume. Start there for the state of the research; use [where we are](start/where-we-are.md) for the measured evidence behind each number.

## Understand the project

| If you want to… | Start here |
|---|---|
| Understand the idea in five minutes | [What UOR-R4 is](start/what-is-uor-r4.md), then the [glossary](start/glossary.md) and [FAQ](start/faq.md) |
| See the measured state, with numbers | [The R4 line](r4-line/README.md) for the active work; [where we are](start/where-we-are.md), [PLAN](../PLAN.md) and rendered [STATE](../STATE.md) for this repository's record |
| Know where it is going | [Where we're going](start/where-were-going.md) and the milestone table in [ROADMAP](../ROADMAP.md) |
| See each transformer part beside its replacement | [Transformer vs geometry](start/transformer-vs-geometry.md) |
| Find your way around the folders | [How the repository is laid out](start/repository-layout.md) |
| Learn what will ship | [The three products](products/README.md): [model](products/language-model.md), [web client](products/web-client.md), [desktop client](products/desktop-client.md) |

## Research

| If you want to… | Start here |
|---|---|
| Know every line, its result and where it stopped | [The research journal](research/JOURNAL.md) |
| See what the project knows | [Findings](research/findings.md) and [open questions](research/open-questions.md) |
| Check whether a mechanism is alive and what would reopen it | [The mechanism board](mechanisms/README.md): ACTIVE, READY or PARKED, one page per mechanism |
| Learn the mathematics | [The geometry of UOR-R4](geometry/README.md): primes and zeta phases, quaternions, E8/H4 and the 600-cell, SpiralCore, the Hopf map, VSA and Hamming distance |
| Follow results as they land | [Research notebooks](research/notebook/README.md), one page per line |
| Read how the project got here | [History](research/history.md) and the [research lines](research/lines/README.md) |
| Find an old record | [Archive catalog](../archive/CATALOG.md): every dated record, kept byte-identical |

## Model and serving

| If you want to… | Start here |
|---|---|
| Follow the model from text in to word out | [The model, end to end](model/architecture.md) and the [pipeline map](model/pipeline-map.md) |
| Understand training | [How the model learns](model/training.md) |
| See the data and tokenizer | [Data and tokenizer](model/data-and-tokenizer.md) |
| Understand serving and export | [Serving and export](model/serving-and-export.md) |
| Work with GPUs and CUDA | [GPUs and CUDA](model/gpu-and-cuda.md) |
| Look up a term or a specification | [Glossary](start/glossary.md), [formal vocabulary](formal_vocabulary.md), [configuration](CONFIGURATION.md), [reference](reference/README.md) |

## Build and contribute

| If you want to… | Start here |
|---|---|
| Contribute code or a reproduction | [CONTRIBUTING](../CONTRIBUTING.md), then the [writing style](STYLE.md) |
| See who works on the project | [Contributors](../CONTRIBUTORS.md) |
| Work as an AI research lab | [AGENTS.md](../AGENTS.md) and the [loop](loop/README.md) |
| Know the rules and who decides | [Charter](../CHARTER.md), [the rules in plain language](rules/README.md), the [decision map](rules/decision-map.md) and the [change log](rules/changes.md) |
| Keep the laptop and storage healthy | [Workspace, storage and hygiene](labs/workspace.md) |

## How the book is organised

- **Start** (`start/`): six short pages for newcomers. Each opens in plain words and ends with sources.
- **Products** (`products/`): the three things the project means to ship, and the release format.
- **Model** (`model/`): the current model path, stage by stage, with what is built and what is missing.
- **Mechanisms** (`mechanisms/`): the board and 28 mechanism pages, each with the same template: the idea, how it works, where it stands, and what would reopen it if PARKED.
- **Geometry** (`geometry/`): the mathematics behind the mechanisms, illustrated.
- **Research** (`research/`): how research is done, the journal, findings, open questions, history, research-line pages and the notebooks.
- **Rules** (`rules/`): the charter explained, where each old decision went, and the change log.

Three directories stay at their old paths because code and tooling read them, and they are not part of the book: `integration/` (the plan and decision index), `harness/` (the research harness) and `labs/` (governance files and records dated 18 or 19 October 2026). Records dated before 18 October 2026 have moved, unchanged, to [`archive/`](../archive/CATALOG.md).

## Conventions

| Convention | Meaning |
|---|---|
| **proof** | Follows from definitions or code |
| **measurement** | From a recorded run, with its artifact linked |
| **hypothesis** | An idea not yet tested |
| ACTIVE / READY / PARKED | On the current model path / built and tested but never trained in / the tested forms failed or broke a rule, and the mechanism stays open |
| `NOT_RUN` | Never run; it is not a pass |

The labels follow [formal_vocabulary.md](formal_vocabulary.md), section 2. A passing test shows that code does what it says; it is not a trained capability. There is no "retired" mechanism status: a failed run closes one configuration, never a mechanism ([charter](../CHARTER.md) §4.1). Writing rules for docs are in [STYLE.md](STYLE.md).

## Go deeper

- [Repository front page](../README.md) · [Charter](../CHARTER.md) · [Plan](../PLAN.md) · live tracker [#2028](https://github.com/UOR-Foundation/uor-r4/issues/2028)
- Code: the active model crate [`crates/uor-r4-discrete`](../crates/uor-r4-discrete/README.md) and the integer serving crate [`crates/uor-r4-integer`](../crates/uor-r4-integer/README.md)
