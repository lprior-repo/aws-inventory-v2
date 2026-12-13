#!/usr/bin/env bash
# Full paired head-to-head. Client pinned to core 0, mock server to core 1.
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/bench.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -q -p bench -p mockserver
cargo build --profile sdk -p sdkxml -q -j1
B=./target/release/bench; X=./target/sdk/sdkxml
P0=(); P1=()
if command -v taskset >/dev/null; then P0=(taskset -c 0); P1=(taskset -c 1); fi
ROUNDS=${ROUNDS:-3}
pkill -f 'target/release/mockserver' || true; sleep 0.3
setsid "${P1[@]}" ./target/release/mockserver 127.0.0.1:18080 1 127.0.0.1:18443 /tmp/mock-cert.pem >/tmp/mock.log 2>&1 </dev/null &
sleep 1
OUT=${OUT:-$(mktemp -d)}
echo "raw results: $OUT" >&2

# Keep the original benchmark CLI and JSON fields. The wrapper adds explicit pair
# metadata so the summary can reject unmatched rounds and compare equal work.
record_arm() {
  local tool=$1 file=$2 round=$3 pair=$4 pair_order=$5 raw
  shift 5
  raw=$("${P0[@]}" "$tool" "$@")
  [[ "$raw" == *'}' ]] || { echo "benchmark emitted invalid JSON for $pair" >&2; exit 1; }
  printf '%s,"round":%s,"pair":"%s","pair_order":"%s"}\n' \
    "${raw%?}" "$round" "$pair" "$pair_order" >> "$file"
}

run_pair() {
  local tool=$1 file=$2 pair=$3 pair_index=$4 mode=$5 first second pair_order
  shift 5
  if (( (r + pair_index) % 2 == 0 )); then
    first=fast; second=sdk; pair_order=fast_first
  else
    first=sdk; second=fast; pair_order=sdk_first
  fi
  record_arm "$tool" "$file" "$r" "$pair" "$pair_order" "$mode" "$first" "$@"
  record_arm "$tool" "$file" "$r" "$pair" "$pair_order" "$mode" "$second" "$@"
}
operation_name() {
  case "$1" in
    views) printf 'ListViews' ;;
    resources) printf 'ListResources' ;;
    roles) printf 'ListRoles' ;;
    instances) printf 'DescribeInstances' ;;
    *) echo "unknown benchmark operation: $1" >&2; exit 2 ;;
  esac
}

for r in $(seq "$ROUNDS"); do
  pair_index=0
  for c in "views 1" "views 16" "resources 1" "resources 16" "resources 100"; do
    set -- $c; op=$1; n=$2; op_name=$(operation_name "$op"); iters=$((20000 / (n + 4) + 200))
    run_pair "$B" "$OUT/cpu.jsonl" "cpu:$op_name:$n" "$pair_index" cpu "$op" "$n" "$iters"
    pair_index=$((pair_index + 1))
  done
  for c in "roles 16 1500" "roles 100 300" "instances 16 400"; do
    set -- $c; op=$1; n=$2; iters=$3; op_name=$(operation_name "$op")
    run_pair "$X" "$OUT/cpu.jsonl" "cpu:$op_name:$n" "$pair_index" cpu "$op" "$n" "$iters"
    pair_index=$((pair_index + 1))
  done
  pair_index=0
  for ep in 127.0.0.1:18080 https://127.0.0.1:18443; do
    transport=http; [[ "$ep" == https://* ]] && transport=https
    for c in "views 16 5000" "resources 16 5000" "resources 100 5000"; do
      set -- $c; op=$1; n=$2; requests=$3; op_name=$(operation_name "$op")
      run_pair "$B" "$OUT/e2e.jsonl" "$transport:$op_name:$n" "$pair_index" run "$op" "$n" 16 "$requests" "$ep" 1
      pair_index=$((pair_index + 1))
    done
    for c in "roles 16 2000" "instances 16 500"; do
      set -- $c; op=$1; n=$2; requests=$3; op_name=$(operation_name "$op")
      run_pair "$X" "$OUT/e2e.jsonl" "$transport:$op_name:$n" "$pair_index" run "$op" "$n" 16 "$requests" "$ep" 1
      pair_index=$((pair_index + 1))
    done
  done
done
cargo run --quiet --locked --offline --manifest-path scripts/summary/Cargo.toml -- bench "$OUT"
