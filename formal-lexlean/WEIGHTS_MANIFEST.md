# `formal-lexlean` Weights & Binary Artifacts Manifest

## 1. In-Repo Weights & WASM Artifacts (Preserved in `formal-lexlean/`)

| Path | Size | Contents |
|---|---:|---|
| `gpu/weights/` | ~302 MB | 518 files (`uor_r4_glm_v8.uorlut.part000..359`, `v9/`, `v10/`, `v12_360m/`, `v13_qwen3_0_6b/`, `v13_qwen3_1_7b/`, `mvm-pkgs/`) |
| `crates/wasm/src/bootstrap_v8.uorlut` | 39 MB | Bootstrap v8 LUT weights |
| `crates/wasm/src/bootstrap_v9.uorgllm` | 6.5 MB | Bootstrap v9 GLLM weights |
| `crates/wasm/src/bootstrap_v12_seed.uorr4` | 4.2 MB | Bootstrap v12 seed weights |
| `crates/wasm/src/bootstrap_v8_seed.uorlut` | 128 KB | Bootstrap v8 seed weights |
| `public/lexlean_r4_bg.wasm` | 11 MB | Compiled LexLean R4 browser WASM |
| `wasm-v13-foundry/` | 11 MB | `wasm-v13-foundry` branch (`0b5b6d30a019286269d432a625eb7d9c7a339b1b`, includes `pkg/uor_foundry_v13_wasm_bg.wasm`) |

## 2. Externalized Orphan Weight Branches (~4.71 GB Total)

The 4 large standalone weight branches from [`casey-allard/lexlean-r4`](https://github.com/casey-allard/lexlean-r4) (orphan git histories with no common ancestor with `main`) are archived in both Hugging Face (`caseyallard/uor-r4-store`) and `wick`:

| Source Branch | Upstream Commit SHA | Files / Size | Hugging Face Location (`caseyallard/uor-r4-store`) | `wick` Archive Mirror |
|---|---|---:|---|---|
| `weights-v12-360m` | `e2b5b8ce19aa72636db198509294631e64833ee4` | 285 / ~281 MB | [lexlean-r4/weights/weights-v12-360m](https://huggingface.co/datasets/caseyallard/uor-r4-store/tree/main/lexlean-r4/weights/weights-v12-360m) (`1fbede8cb50330cbfe4b2ddc133842002599dffe`) | `wick:/mnt/nvme2tb/archive/lexlean-r4-weights/weights-v12-360m` |
| `weights-v13-qwen3-0.6b` | `081cb4f9cdf0e4e9dd1a160fa014615cb81db10e` | 626 / ~1,024 MB | [lexlean-r4/weights/weights-v13-qwen3-0.6b](https://huggingface.co/datasets/caseyallard/uor-r4-store/tree/main/lexlean-r4/weights/weights-v13-qwen3-0.6b) (`4e8fd3bc80bd0770b3666cde4ffce868309e0ecb`) | `wick:/mnt/nvme2tb/archive/lexlean-r4-weights/weights-v13-qwen3-0.6b` |
| `weights-v13-qwen3-0.6b-foundry` | `3b04cd460735af679d912ce749e6e4bb2bccc0b0` | 238 / ~677 MB | [lexlean-r4/weights/weights-v13-qwen3-0.6b-foundry](https://huggingface.co/datasets/caseyallard/uor-r4-store/tree/main/lexlean-r4/weights/weights-v13-qwen3-0.6b-foundry) (`216b0b1c2a748c7d3f7ccc30b340fcfe91a837d3`) | `wick:/mnt/nvme2tb/archive/lexlean-r4-weights/weights-v13-qwen3-0.6b-foundry` |
| `weights-v13-qwen3-1.7b` | `b35a6dcce1c527d91402a07dfa9ebd0928ee28f7` | 1,657 / ~2,719 MB | [lexlean-r4/weights/weights-v13-qwen3-1.7b](https://huggingface.co/datasets/caseyallard/uor-r4-store/tree/main/lexlean-r4/weights/weights-v13-qwen3-1.7b) (`53a69a36f2e14ea6dc71a8224fb8e6676a325731`) | `wick:/mnt/nvme2tb/archive/lexlean-r4-weights/weights-v13-qwen3-1.7b` |
