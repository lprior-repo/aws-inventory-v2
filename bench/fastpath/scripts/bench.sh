#!/usr/bin/env bash
# Full head-to-head. Client pinned to core 0, mock server to core 1.
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/bench.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -q -p bench -p mockserver
cargo build --profile sdk -p sdkxml -q -j1
B=./target/release/bench; X=./target/sdk/sdkxml
# Pin client/server to separate cores where taskset exists (Linux); run unpinned elsewhere.
if command -v taskset >/dev/null; then P0="taskset -c 0"; P1="taskset -c 1"; else P0=""; P1=""; fi
ROUNDS=${ROUNDS:-3}
pkill -f 'target/release/mockserver' || true; sleep 0.3
setsid nohup $P1 ./target/release/mockserver 127.0.0.1:18080 1 127.0.0.1:18443 /tmp/mock-cert.pem >/tmp/mock.log 2>&1 </dev/null &
sleep 1
OUT=${OUT:-$(mktemp -d)}
echo "raw results: $OUT" >&2
for r in $(seq "$ROUNDS"); do
  for c in "views 1" "views 16" "resources 1" "resources 16" "resources 100"; do
    set -- $c; n=$2
    $P0 $B cpu fast $1 $n $(( 400000 / (n + 4) )) >> $OUT/cpu.jsonl
    $P0 $B cpu sdk  $1 $n $(( 20000 / (n + 4) + 200 )) >> $OUT/cpu.jsonl
  done
  for c in "roles 16 20000 1500" "roles 100 4000 300" "instances 16 5000 400"; do
    set -- $c
    $P0 $X cpu fast $1 $2 $3 >> $OUT/cpu.jsonl
    $P0 $X cpu sdk  $1 $2 $4 >> $OUT/cpu.jsonl
  done
  for ep in 127.0.0.1:18080 https://127.0.0.1:18443; do
    for c in "views 16" "resources 16" "resources 100"; do
      set -- $c
      $P0 $B run fast $1 $2 16 40000 $ep 1 >> $OUT/e2e.jsonl
      $P0 $B run sdk  $1 $2 16 5000  $ep 1 >> $OUT/e2e.jsonl
    done
    for c in "roles 16 20000 2000" "instances 16 4000 500"; do
      set -- $c
      $P0 $X run fast $1 $2 16 $3 $ep 1 >> $OUT/e2e.jsonl
      $P0 $X run sdk  $1 $2 16 $4 $ep 1 >> $OUT/e2e.jsonl
    done
  done
done
cargo run --quiet --locked --offline --manifest-path scripts/summary/Cargo.toml -- bench "$OUT"
