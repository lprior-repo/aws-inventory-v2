#!/usr/bin/env bash
# Full head-to-head: generated PGCOPY fast path vs official Rust SDK.
# Client pinned to core 0, mock server to core 1. Prints markdown tables.
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/bench.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -q
B=./target/release/bench
ROUNDS=${ROUNDS:-3}
pkill -f 'target/release/mockserver' || true; sleep 0.3
setsid nohup taskset -c 1 ./target/release/mockserver 127.0.0.1:18080 1 127.0.0.1:18443 /tmp/mock-cert.pem >/tmp/mock.log 2>&1 </dev/null &
sleep 1
OUT=$(mktemp -d)
for r in $(seq "$ROUNDS"); do
  for c in "views 1" "views 16" "resources 1" "resources 16" "resources 100"; do
    set -- $c; n=$2
    taskset -c 0 $B cpu fast $1 $n $(( 400000 / (n + 4) )) >> $OUT/cpu.jsonl
    taskset -c 0 $B cpu sdk  $1 $n $(( 20000 / (n + 4) + 200 )) >> $OUT/cpu.jsonl
  done
  for ep in 127.0.0.1:18080 https://127.0.0.1:18443; do
    for c in "views 16" "resources 16" "resources 100"; do
      set -- $c
      taskset -c 0 $B run fast $1 $2 16 40000 $ep 1 >> $OUT/e2e.jsonl
      taskset -c 0 $B run sdk  $1 $2 16 5000  $ep 1 >> $OUT/e2e.jsonl
    done
  done
done
python3 - "$OUT" <<'PY'
import json, sys, collections
out = sys.argv[1]
cpu = collections.defaultdict(list)
for l in open(f"{out}/cpu.jsonl"):
    r = json.loads(l); cpu[(r['op'], r['items'], r['client'])].append(r['ns_per_req'])
print("### Client CPU per request, in-process (no network), best of rounds\n")
print("| case | generated | official SDK | speedup | generated req/s/core |\n|---|---|---|---|---|")
for op, n in [('ListViews',1),('ListViews',16),('ListResources',1),('ListResources',16),('ListResources',100)]:
    f, s = min(cpu[(op,n,'fast')]), min(cpu[(op,n,'sdk')])
    print(f"| {op} ×{n} | {f/1000:.2f} µs | {s/1000:.1f} µs | **{s/f:.0f}×** | {1e9/f:,.0f} |")
e2e = collections.defaultdict(list)
for l in open(f"{out}/e2e.jsonl"):
    r = json.loads(l); e2e[(r['tls'], r['op'], r['items'], r['client'])].append(r)
for tls in (False, True):
    print(f"\n### End-to-end loopback {'HTTPS (rustls/aws-lc-rs)' if tls else 'HTTP'}, concurrency 16, 1 client core (best of rounds)\n")
    print("| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |\n|---|---|---|---|---|---|---|")
    for op, n in [('ListViews',16),('ListResources',16),('ListResources',100)]:
        for c in ('fast', 'sdk'):
            rs = e2e[(tls, op, n, c)]; b = max(rs, key=lambda r: r['req_per_s'])
            name = 'generated' if c == 'fast' else 'SDK'
            print(f"| {op} ×{n} | {name} | {b['req_per_s']:,.0f} | {b['cpu_us_per_req']:.1f} ({b['user_us_per_req']:.1f}+{b['sys_us_per_req']:.1f}) | {b['p50_us']:.0f} µs | {b['p99_us']:.0f} µs | {sum(r['requests'] for r in rs):,} |")
PY
