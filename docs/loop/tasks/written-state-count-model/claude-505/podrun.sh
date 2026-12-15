#!/bin/bash
# usage: podrun.sh NAME SK SEED PRETRAIN_TOKENS PRETRAIN_STAGES SFT_TOKENS
set -euo pipefail
NAME=$1 SK=$2 SEED=$3 PT=$4 PS=$5 ST=$6
W=/workspace/c505; OUT=$W/runs/$NAME; IN=$W/in
BIN=${C505_BIN:-$W/bin/butterfly-v4}
if [[ -e $OUT ]]; then echo "ERROR: $OUT exists" >&2; exit 1; fi
mkdir -p $OUT/artifacts $OUT/evidence $OUT/stages
export CUDA_DISABLE_PTX_JIT=1
( while true; do nvidia-smi -i ${CUDA_GPU:-0} --query-gpu=memory.used --format=csv,noheader,nounits; sleep 5; done ) > $OUT/gpumem.log 2>&1 &
SAMP=$!
trap "kill $SAMP 2>/dev/null || true" EXIT
SFTARGS=(--sft-tokens "$ST")
CUDA_VISIBLE_DEVICES=${CUDA_GPU:-0} $BIN train-int \
  --corpus-dir $IN/corpus --heldout $IN/heldout.u16 --tokenizer $IN/tokenizer.json --m2-dir $IN/m2 \
  --dim 1024 --layers 6 --reglu-branches 4 --pkm-heads 8 --pkm-sub-keys "$SK" \
  --carry-band 0 --vocab-table sorted --lookback 0 \
  --loss-k 64 --pretrain-tokens "$PT" --pretrain-stages "$PS" "${SFTARGS[@]}" --sft-eos-shift 2 \
  --batch 170 --seq-len 512 --lr-q8 8192 --wd-shift 20 --eps 16 --seed "$SEED" \
  --stage-ckpt-dir $OUT/stages \
  --out-ckpt $OUT/artifacts/$NAME.uorbfy04 \
  --out-replay $OUT/evidence/${NAME}_replay_fixture.json \
  --out-report $OUT/evidence/${NAME}_report.json > $OUT/train.log 2>&1 && RC=0 || RC=$?
echo "PEAK_GPU_MIB $(sort -n $OUT/gpumem.log | tail -1)" >> $OUT/train.log
echo "RUN_DONE $NAME rc=$RC" >> $OUT/train.log
