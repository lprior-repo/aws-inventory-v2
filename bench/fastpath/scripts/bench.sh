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
      $P0 $B uring $1 $2 16 40000 $ep >> $OUT/e2e.jsonl
      $P0 $B run sdk  $1 $2 16 5000  $ep 1 >> $OUT/e2e.jsonl
    done
    for c in "roles 16 20000 2000" "instances 16 4000 500"; do
      set -- $c
      $P0 $X run fast $1 $2 16 $3 $ep 1 >> $OUT/e2e.jsonl
      $P0 $X uring $1 $2 16 $3 $ep >> $OUT/e2e.jsonl
      $P0 $X run sdk  $1 $2 16 $4 $ep 1 >> $OUT/e2e.jsonl
    done
  done
done
python3 - "$OUT" <<'PY'
import json, sys, collections
out = sys.argv[1]
cpu = collections.defaultdict(list)
for l in open(f"{out}/cpu.jsonl"):
    r = json.loads(l); cpu[(r['op'], r['items'], r['client'])].append(r)
print("### Client CPU per request, in-process (no network), best of rounds\n")
print("| case | protocol | generated | official SDK | speedup | generated throughput |\n|---|---|---|---|---|---|")
proto = {'ListViews':'restJson1','ListResources':'restJson1','ListRoles':'awsQuery (XML)','DescribeInstances':'ec2Query (XML)'}
for op, n in [('ListViews',1),('ListViews',16),('ListResources',1),('ListResources',16),('ListResources',100),('ListRoles',16),('ListRoles',100),('DescribeInstances',16)]:
    f = min(cpu[(op,n,'fast')], key=lambda r: r['ns_per_req']); s = min(cpu[(op,n,'sdk')], key=lambda r: r['ns_per_req'])
    gb = f" ({f['gb_per_s']:.1f} GB/s)" if 'gb_per_s' in f else ''
    print(f"| {op} ×{n} | {proto[op]} | {f['ns_per_req']/1000:.2f} µs | {s['ns_per_req']/1000:.1f} µs | **{s['ns_per_req']/f['ns_per_req']:.0f}×** | {1e9/f['ns_per_req']:,.0f} req/s/core{gb} |")
e2e = collections.defaultdict(list)
for l in open(f"{out}/e2e.jsonl"):
    r = json.loads(l); e2e[(r['tls'], r['op'], r['items'], r['client'] + ('/uring' if r.get('io') == 'uring' else ''))].append(r)
for tls in (False, True):
    print(f"\n### End-to-end loopback {'HTTPS (rustls/aws-lc-rs)' if tls else 'HTTP'}, concurrency 16, one client core (best of rounds)\n")
    print("| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |\n|---|---|---|---|---|---|---|")
    for op, n in [('ListViews',16),('ListResources',16),('ListResources',100),('ListRoles',16),('DescribeInstances',16)]:
        for c, name in (('fast','generated, tokio'),('fast/uring','generated, io_uring'),('sdk','SDK')):
            rs = e2e.get((tls, op, n, c))
            if not rs: continue
            b = max(rs, key=lambda r: r['req_per_s'])
            print(f"| {op} ×{n} | {name} | {b['req_per_s']:,.0f} | {b['cpu_us_per_req']:.1f} ({b['user_us_per_req']:.1f}+{b['sys_us_per_req']:.1f}) | {b['p50_us']:.0f} µs | {b['p99_us']:.0f} µs | {sum(r['requests'] for r in rs):,} |")
PY
