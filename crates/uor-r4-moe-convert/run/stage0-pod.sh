#!/usr/bin/env bash
# claude-536 stage 0 on one rented GPU pod. The crate is copied to $W/src/uor-r4-moe-convert first
# (uor-pod ssh POD -- 'tar xzf - -C /workspace/c536/src' < crate.tgz); then, on the pod:
#   nohup bash /workspace/c536/src/uor-r4-moe-convert/run/stage0-pod.sh > /dev/null 2>&1 &
# Writes $W/out/{run.log,ppl.json,g0.json} and a DONE or FAILED marker.
set -euo pipefail
W=/workspace/c536
mkdir -p "$W/model" "$W/text" "$W/out"
exec > >(tee -a "$W/out/run.log") 2>&1
trap 'echo "[pod] FAILED at line $LINENO $(date -u +%FT%TZ)"; touch "$W/out/FAILED"' ERR
echo "[pod] start $(date -u +%FT%TZ)"
nvidia-smi --query-gpu=name,memory.total,driver_version,compute_cap --format=csv,noheader
df -h /workspace | tail -1

# Model: Qwen/Qwen3.6-35B-A3B (Apache-2.0, ungated), weights + tokenizer only, in the background.
python3 -m pip install -q -U "huggingface_hub[hf_transfer]" 2>/dev/null ||
  python3 -m pip install -q -U --break-system-packages "huggingface_hub[hf_transfer]"
HF_HUB_ENABLE_HF_TRANSFER=1 hf download Qwen/Qwen3.6-35B-A3B \
  --include "*.safetensors" --include "tokenizer.json" --include "config.json" \
  --local-dir "$W/model" > "$W/out/download.log" 2>&1 &
DL=$!

# Text: two books to distil on, a third to score on (ORDER, reference check and G0).
for id in 1342 2701 98; do
  curl -sfL "https://www.gutenberg.org/cache/epub/$id/pg$id.txt" -o "$W/text/pg$id.txt"
done
wc -c "$W"/text/*.txt

# Build.
if ! command -v cargo > /dev/null; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.97.1
fi
. "$HOME/.cargo/env"
cd "$W/src/uor-r4-moe-convert"
CUDA_COMPUTE_CAP=$(nvidia-smi --query-gpu=compute_cap --format=csv,noheader | head -1 | tr -d .) \
  cargo build --release --features cuda
echo "[pod] built $(date -u +%FT%TZ)"

wait "$DL"
du -sh "$W/model"
# The checkpoint is 26 shards (model.safetensors.index.json); fewer means the download is incomplete.
n=$(ls "$W"/model/*.safetensors | wc -l)
[ "$n" -eq 26 ] || { echo "[pod] only $n of 26 weight shards"; false; }
echo "[pod] model ready $(date -u +%FT%TZ)"

B=target/release/stage0
M=(--model "$W/model" --tokenizer "$W/model/tokenizer.json")
"$B" ppl "${M[@]}" --eval "$W/text/pg98.txt" --out "$W/out/ppl.json"
echo "[pod] ppl done $(date -u +%FT%TZ)"
"$B" g0 "${M[@]}" --train "$W/text/pg1342.txt,$W/text/pg2701.txt" --eval "$W/text/pg98.txt" \
  --layers 2,3 --out "$W/out/g0.json"
echo "[pod] DONE $(date -u +%FT%TZ)"
touch "$W/out/DONE"
