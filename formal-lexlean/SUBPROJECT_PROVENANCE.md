# `formal-lexlean` Subproject Provenance

This directory is the imported formalization subproject from [`casey-allard/lexlean-r4`](https://github.com/casey-allard/lexlean-r4) (a pure LexLean + PrismPM implementation of UOR-R4, slices `R4-01`..`R4-28`).

## Authority & Precedence

- **`UOR-Foundation/uor-r4` supersedes anything outside `formal-lexlean/`.** Where `formal-lexlean/` overlaps with root `crates/`, `docs/`, `formal/`, `formal-mathlib/`, or the active frontier track (`casey-allard/R4`), the root `uor-r4` (and frontier `R4`) definitions and implementations take precedence.
- `formal-lexlean/` is excluded from the root Cargo workspace (`Cargo.toml` `[workspace].exclude`) and its upstream CI workflows were moved to `upstream-github-workflows/` so it builds and verifies independently as a self-contained formalization subproject.

## Imported Commits

| Source Branch | Upstream Commit SHA | Target Path |
|---|---|---|
| `main` | `fee82f8a21c344ca4a2acf71e99a4ab606e4aa04` | `formal-lexlean/` (7,370 files, ~524.5 MB including in-repo weights & WASM assets) |
| `wasm-v13-foundry` | `0b5b6d30a019286269d432a625eb7d9c7a339b1b` | `formal-lexlean/wasm-v13-foundry/` (6 files, ~11 MB) |

For the 4 orphan multi-hundred-MB weight branches (`weights-v12-360m`, `weights-v13-qwen3-0.6b`, `weights-v13-qwen3-0.6b-foundry`, `weights-v13-qwen3-1.7b`), see [WEIGHTS_MANIFEST.md](./WEIGHTS_MANIFEST.md).
