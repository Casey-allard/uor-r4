#!/usr/bin/env bash
# claude-536 stage 0, arm 2: is the G0 gap data-limited or capacity-limited?
# Arm 1 (400 steps, 48 sequences) left train 0.24-0.28, val 0.39, eval 0.52-0.54 against the 0.05 bar.
# Same layers, same eval book, 12x the training text and 7.5x the steps, two runs side by side:
# `tern` (ternary weights alone) and `all` (the G0 configuration).
set -euo pipefail
W=/workspace/c536
exec > >(tee -a "$W/out/arm2.log") 2>&1
trap 'echo "[pod] FAILED at line $LINENO $(date -u +%FT%TZ)"; touch "$W/out/FAILED2"' ERR
. "$HOME/.cargo/env" 2> /dev/null || true
cd "$W/src/uor-r4-moe-convert"
CUDA_COMPUTE_CAP=$(nvidia-smi --query-gpu=compute_cap --format=csv,noheader | head -1 | tr -d .) \
  cargo build --release --features cuda
B=target/release/stage0
A=(--model "$W/model" --tokenizer "$W/model/tokenizer.json"
  --train "$W/text/pg1342.txt,$W/text/pg2701.txt" --eval "$W/text/pg98.txt"
  --layers 2,3 --train-seqs 600 --val-seqs 8 --eval-seqs 8 --steps 3000 --lr 1e-4)
"$B" g0 "${A[@]}" --train-repl tern --out "$W/out/g0-arm2-tern.json" > "$W/out/arm2-tern.log" 2>&1 &
T=$!
"$B" g0 "${A[@]}" --train-repl all --out "$W/out/g0-arm2-all.json" > "$W/out/arm2-all.log" 2>&1 &
L=$!
wait "$T"
wait "$L"
echo "[pod] DONE2 $(date -u +%FT%TZ)"
touch "$W/out/DONE2"
