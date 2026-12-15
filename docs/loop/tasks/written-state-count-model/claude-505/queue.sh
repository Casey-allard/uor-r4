#!/bin/bash
# claude-505 queue (v2, amendment 6 Dec): runs sk16, sk32, sk64 for each seed in SEEDS, one at a
# time on GPU GPU. A run whose folder exists without a RUN_DONE line is waited for, not restarted.
# A crashed run (rc != 0) is rerun once with the same seed under NAME-r2.
# While the queue lives it renews lease LEASE to now + 2 h every 20 min, so the lease lapses on
# its own within 2 h if the queue dies.
# usage: queue.sh "SEED [SEED...]" GPU LEASE ["ARMS"]   (ARMS default "16 32 64")
set -u
SEEDS=$1 GPU=$2 LEASE=$3 ARMS=${4:-"16 32 64"}
W=/workspace/c505
renew() { python3 - "$LEASE" <<'PY'
import json, datetime, sys
p = f"/root/leases/{sys.argv[1]}.json"
d = json.load(open(p))
now = datetime.datetime.now(datetime.timezone.utc)
d["renewed"] = now.strftime("%Y-%m-%dT%H:%M:%SZ")
d["expires"] = (now + datetime.timedelta(hours=2)).strftime("%Y-%m-%dT%H:%M:%SZ")
json.dump(d, open(p, "w"), indent=2)
PY
}
( while true; do renew; sleep 1200; done ) &
RENEW=$!
trap 'kill $RENEW 2>/dev/null' EXIT
for SEED in $SEEDS; do
  for SK in $ARMS; do
    NAME=s${SEED}-sk${SK}
    L=$W/runs/$NAME/train.log
    if [[ -f $L ]] && ! grep -q "RUN_DONE $NAME" $L; then
      echo "WAIT $NAME $(date -u +%FT%TZ)"
      until grep -q "RUN_DONE $NAME" $L; do sleep 60; done
    elif [[ ! -f $L ]]; then
      echo "START $NAME $(date -u +%FT%TZ)"
      CUDA_GPU=$GPU $W/podrun.sh $NAME $SK $SEED 200000000 2 50000000
    fi
    if ! grep -q "RUN_DONE $NAME rc=0" $L; then
      echo "CRASH $NAME $(date -u +%FT%TZ); rerun once"
      CUDA_GPU=$GPU $W/podrun.sh $NAME-r2 $SK $SEED 200000000 2 50000000
      grep -q "RUN_DONE $NAME-r2 rc=0" $W/runs/$NAME-r2/train.log || echo "CRASH_TWICE $NAME"
    fi
    echo "END $NAME $(date -u +%FT%TZ)"
  done
done
echo QUEUE_DONE
