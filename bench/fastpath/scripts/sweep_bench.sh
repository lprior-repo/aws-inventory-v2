#!/usr/bin/env bash
# fastsweep benchmark: one account, every region, simulated 50 +/- 20 ms latency per call,
# TLS on, a private PostgreSQL 16 cluster on a unix socket. The mock serves pre-built
# (cached) responses: it is started with --warm, so every page of the scale is generated
# before the first sweep.
#
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/sweep_bench.sh
#   FASTPATH_MODELS=... SCENARIO=deep RUNS=3 ./scripts/sweep_bench.sh
#
# SCENARIO selects the workload:
#   default  10,000 resources, the model's own page sizes (~700 requests); one sweep per run
#   bigaccount  about 20,000 resources in 17 regions at the model's page sizes, no page cap. Region
#            0 is hot: 6,000 instances (1000 per page), 5,000 log groups, 3,000 SSM parameters and 2,000
#            Lambda functions. The rest is spread over the other cells. Latency 80 +/- 30 ms. Two
#            sweeps per run, as in deep.
#   deep     100,000 resources in 5 regions, every page capped at 100 items (--page-cap 100):
#            ~1200 pages, 28 chains of 20 or more pages, the deepest 59. (At 17 regions the
#            same resources split into 673 chains and no chain is deeper than 17 pages.)
#            Two sweeps per run: the first is not recorded and gives the second the learned
#            page counts that shard the deep chains; the second is the measured one.
# Knobs (environment): SCENARIO (default), RUNS (5 for default, 3 for deep), RESOURCES, REGIONS
# and PAGE_CAP (set by SCENARIO; PAGE_CAP= empty for none), PRIME_SWEEPS (0 for default, 1 for
# deep and bigaccount: unrecorded sweeps before each measured one), HOT_ITEMS (set by SCENARIO
# for bigaccount), SHARD_PAGES (unset: the sweep's default;
# 0 turns sharding off, for the before arm), LATENCY_MS (50),
# JITTER_MS (20), ACCEPT_DELAY_MS (0: delay per new connection, standing in for the TLS handshake
# round trips), MOCK_CPU (1: CPU the mock is pinned to, empty for none), OUT (results dir),
# BENCH_TMP (/tmp: where the database cluster lives), MOCK_PORT, PG_PORT, SWEEP_BIN (a
# prebuilt fastsweep to measure instead of the one built here). MAX_CONNECTIONS is optional.
# Set REUSE_CONNECTIONS=1 when measuring a binary that supports the opt-in pool.
# THROTTLE_MODEL=aws turns on the mock's token buckets with the published AWS limits (the
# mockserver's --throttle-model aws). THROTTLE_BUCKETS is a space-separated list of svc[:op]=C/R
# overrides (--throttle-bucket). ADAPTIVE_NAME_SHARDS=1 passes --adaptive-name-shards to the sweep.
# Each run's mock counters (/__stats, with throttled responses per service and region) are kept
# as stats_<run>.json in OUT.
# The mock is loopback and its latency is simulated: see bench/fastpath/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${FASTPATH_MODELS:?set FASTPATH_MODELS to the models directory}"
SCENARIO=${SCENARIO:-default}
case "$SCENARIO" in
  default) SCENARIO_RESOURCES=10000; SCENARIO_REGIONS=17; SCENARIO_PAGE_CAP=; SCENARIO_RUNS=5; SCENARIO_PRIME=0; SCENARIO_HOT=; SCENARIO_LATENCY=50; SCENARIO_JITTER=20 ;;
  bigaccount) SCENARIO_RESOURCES=20000; SCENARIO_REGIONS=17; SCENARIO_PAGE_CAP=; SCENARIO_RUNS=3; SCENARIO_PRIME=1
    SCENARIO_HOT="DescribeInstances=6000,DescribeLogGroups=5000,DescribeParameters=3000,ListFunctions=2000"
    SCENARIO_LATENCY=80; SCENARIO_JITTER=30 ;;
  deep) SCENARIO_RESOURCES=100000; SCENARIO_REGIONS=5; SCENARIO_PAGE_CAP=100; SCENARIO_RUNS=3; SCENARIO_PRIME=1; SCENARIO_HOT=; SCENARIO_LATENCY=50; SCENARIO_JITTER=20 ;;
  *) echo "SCENARIO must be default, deep or bigaccount, not '$SCENARIO'" >&2; exit 2 ;;
esac
RUNS=${RUNS:-$SCENARIO_RUNS}
RESOURCES=${RESOURCES:-$SCENARIO_RESOURCES}
PAGE_CAP=${PAGE_CAP-$SCENARIO_PAGE_CAP}
PRIME_SWEEPS=${PRIME_SWEEPS:-$SCENARIO_PRIME}
SHARD_PAGES=${SHARD_PAGES-}
REGIONS=${REGIONS:-$SCENARIO_REGIONS}
LATENCY_MS=${LATENCY_MS:-$SCENARIO_LATENCY}
JITTER_MS=${JITTER_MS:-$SCENARIO_JITTER}
ACCEPT_DELAY_MS=${ACCEPT_DELAY_MS:-0}
HOT_ITEMS=${HOT_ITEMS-$SCENARIO_HOT}
MOCK_CPU=${MOCK_CPU-1}
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
PG_PORT=${PG_PORT:-55433}
MOCK_PORT=${MOCK_PORT:-18443}
OUT=${OUT:-$(mktemp -d /tmp/fastsweep-results.XXXXXX)}
mkdir -p "$OUT"
# The PostgreSQL cluster lives under BENCH_TMP (default /tmp). A deep sweep writes gigabytes of
# WAL in one transaction: keep that filesystem big enough, or point BENCH_TMP at one that is.
WORK=$(mktemp -d "${BENCH_TMP:-/tmp}/fastsweep-bench.XXXXXX")
SOCK=$WORK/sock
AS=()
if [ "$(id -u)" = 0 ]; then AS=(runuser -u nobody --); fi
PIN=()
if [ -n "$MOCK_CPU" ] && command -v taskset >/dev/null; then PIN=(taskset -c "$MOCK_CPU"); fi

cargo build --release -q -p sweep -p mockserver
TARGET_DIR=${CARGO_TARGET_DIR:-target}
SWEEP=${SWEEP_BIN:-$TARGET_DIR/release/fastsweep}
MOCK=$TARGET_DIR/release/mockserver

MOCK_PID=
cleanup() {
  [ -n "$MOCK_PID" ] && kill "$MOCK_PID" 2>/dev/null || true
  "${AS[@]}" "$PGBIN/pg_ctl" -D "$WORK/pg/data" -m fast -w stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# Private cluster: unix socket only, trust auth, started as nobody when we are root.
mkdir -p "$SOCK" "$WORK/pg"
if [ "$(id -u)" = 0 ]; then chown -R nobody:nogroup "$WORK"; fi
"${AS[@]}" "$PGBIN/initdb" -D "$WORK/pg/data" -U postgres --auth=trust -E UTF8 --locale=C >/dev/null
cat >> "$WORK/pg/data/postgresql.conf" <<CONF
listen_addresses = ''
unix_socket_directories = '$SOCK'
port = $PG_PORT
CONF
"${AS[@]}" "$PGBIN/pg_ctl" -D "$WORK/pg/data" -l "$WORK/pg/log" -w -t 120 start >/dev/null
DB="postgres://postgres@localhost/postgres?host=$SOCK&port=$PG_PORT&sslmode=disable"

# Mock: TLS, the requested scale, cached responses (warmed up front), latency, no faults.
MOCK_EXTRA=()
if [ -n "$PAGE_CAP" ]; then MOCK_EXTRA=(--page-cap "$PAGE_CAP"); fi
if [ -n "$HOT_ITEMS" ]; then MOCK_EXTRA+=(--hot-region 0 --hot-items "$HOT_ITEMS"); fi
if [ -n "${THROTTLE_MODEL:-}" ]; then MOCK_EXTRA+=(--throttle-model "$THROTTLE_MODEL"); fi
for b in ${THROTTLE_BUCKETS:-}; do MOCK_EXTRA+=(--throttle-bucket "$b"); done
"${PIN[@]}" "$MOCK" synth --models "$FASTPATH_MODELS" --listen "127.0.0.1:$MOCK_PORT" \
  --cert-out "$WORK/ca.pem" --resources "$RESOURCES" --regions-count "$REGIONS" \
  --latency-ms "$LATENCY_MS" --jitter-ms "$JITTER_MS" --accept-delay-ms "$ACCEPT_DELAY_MS" \
  --stats --warm "${MOCK_EXTRA[@]}" \
  >"$OUT/mock.out" 2>"$OUT/mock.err" &
MOCK_PID=$!
# Warm-up runs before the listener opens: allow up to two minutes.
for _ in $(seq 1200); do grep -q listening "$OUT/mock.out" 2>/dev/null && break; sleep 0.1; done
grep -q listening "$OUT/mock.out" || { echo "mock did not start; see $OUT/mock.err" >&2; exit 1; }

# Mock CPU ticks (utime + stime from /proc/<pid>/stat), read around each sweep.
mock_ticks() {
  sed 's/.*) //' "/proc/$MOCK_PID/stat" | awk '{ print $12 + $13 }'
}
MOCK_TICKS="$OUT/mock_ticks.tsv"
: > "$MOCK_TICKS"
# Kernel accept-queue overflows (TcpExt ListenOverflows), read around each sweep.
listen_overflows() {
  awk '/^TcpExt:/ { if (!h) { for (i = 2; i <= NF; i++) n[i] = $i; h = 1 }
                    else { for (i = 2; i <= NF; i++) if (n[i] == "ListenOverflows") print $i } }' /proc/net/netstat
}
OVERFLOWS="$OUT/listen_overflows.tsv"
: > "$OVERFLOWS"
# Connections the mock has accepted (its /__stats). The stats request itself is one accepted
# connection, counted in the value read after the sweep, so a sweep's count is the difference
# less one.
mock_accepts() {
  curl -s --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" \
    | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["connections"])'
}
CONNS="$OUT/connections.tsv"
: > "$CONNS"

export AWS_ACCESS_KEY_ID=AKIDBENCHEXAMPLE AWS_SECRET_ACCESS_KEY=bench-not-a-real-secret
unset AWS_SESSION_TOKEN
# --include list_resources: the opt-in Resource Explorer operation, so the workload matches the
# earlier measurements (the sweep runs it only when asked).
SWEEP_ARGS=(--endpoint-override "https://127.0.0.1:$MOCK_PORT" --ca-file "$WORK/ca.pem" --include list_resources)
if [ -n "$SHARD_PAGES" ]; then SWEEP_ARGS+=(--shard-pages "$SHARD_PAGES"); fi
if [ -n "${MAX_CONNECTIONS:-}" ]; then SWEEP_ARGS+=(--max-connections "$MAX_CONNECTIONS"); fi
if [ "${REUSE_CONNECTIONS:-0}" = 1 ]; then SWEEP_ARGS+=(--reuse-connections); fi
if [ "${ADAPTIVE_NAME_SHARDS:-0}" = 1 ]; then SWEEP_ARGS+=(--adaptive-name-shards); fi

for i in $(seq "$RUNS"); do
  rc=0
  for _ in $(seq "$PRIME_SWEEPS"); do
    prc=0
    FASTSWEEP_DATABASE_URL="$DB" "$SWEEP" "${SWEEP_ARGS[@]}" >"$OUT/prime$i.txt" 2>&1 || prc=$?
    # Exit 3 is a partial sweep (some scopes incomplete): a valid priming sweep under faults.
    [ "$prc" = 0 ] || [ "$prc" = 3 ] \
      || { echo "priming sweep failed in run $i; see $OUT/prime$i.txt" >&2; exit 1; }
  done
  before=$(mock_ticks)
  ov_before=$(listen_overflows)
  acc_before=$(mock_accepts)
  FASTSWEEP_DATABASE_URL="$DB" "$SWEEP" "${SWEEP_ARGS[@]}" --json-report "$OUT/run$i.json" \
    >"$OUT/run$i.txt" 2>&1 || rc=$?
  after=$(mock_ticks)
  printf '%s\t%s\t%s\n' "run$i" "$before" "$after" >> "$MOCK_TICKS"
  printf '%s\t%s\t%s\n' "run$i" "$ov_before" "$(listen_overflows)" >> "$OVERFLOWS"
  printf '%s\t%s\t%s\n' "run$i" "$acc_before" "$(mock_accepts)" >> "$CONNS"
  curl -s --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" > "$OUT/stats_run$i.json" || true
  echo "run $i: exit $rc" >&2
  # Exit 3 is a partial sweep: measured, not a failure of the benchmark.
  [ "$rc" = 0 ] || [ "$rc" = 3 ] || exit "$rc"
done
before=$(mock_ticks)
ov_before=$(listen_overflows)
acc_before=$(mock_accepts)
"$SWEEP" "${SWEEP_ARGS[@]}" --no-db --json-report "$OUT/nodb.json" >"$OUT/nodb.txt" 2>&1 || true
printf '%s\t%s\t%s\n' "nodb" "$before" "$(mock_ticks)" >> "$MOCK_TICKS"
printf '%s\t%s\t%s\n' "nodb" "$ov_before" "$(listen_overflows)" >> "$OVERFLOWS"
printf '%s\t%s\t%s\n' "nodb" "$acc_before" "$(mock_accepts)" >> "$CONNS"

python3 -I - "$OUT" "$RUNS" "$RESOURCES" "$REGIONS" "$LATENCY_MS" "$JITTER_MS" "$SCENARIO" "$PAGE_CAP" "$(getconf CLK_TCK)" "$ACCEPT_DELAY_MS" <<'PY'
import json, os, re, statistics, subprocess, sys

out = sys.argv[1]
runs, resources, regions, latency, jitter = map(int, sys.argv[2:7])
scenario, page_cap, clk_tck = sys.argv[7], sys.argv[8], int(sys.argv[9])
ACCEPT_DELAY = sys.argv[10]

def host():
    cpu = "unknown"
    try:
        for line in open("/proc/cpuinfo"):
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    except OSError:
        pass
    mem = "unknown"
    try:
        for line in open("/proc/meminfo"):
            if line.startswith("MemTotal"):
                mem = f"{int(line.split()[1]) // 1024} MiB"
                break
    except OSError:
        pass
    kernel = subprocess.run(["uname", "-sr"], capture_output=True, text=True).stdout.strip()
    return {"nproc": os.cpu_count(), "cpu": cpu, "memory": mem, "kernel": kernel}

def load(name):
    with open(os.path.join(out, name)) as f:
        return json.load(f)

ticks = {}
with open(os.path.join(out, "mock_ticks.tsv")) as f:
    for line in f:
        name, before, after = line.split("\t")
        ticks[name] = (int(before), int(after))

conns = {}
with open(os.path.join(out, "connections.tsv")) as f:
    for line in f:
        name, before, after = line.split("\t")
        # Less one: the stats request that read `after` is itself an accepted connection.
        conns[name] = int(after) - int(before) - 1

overflows = {}
with open(os.path.join(out, "listen_overflows.tsv")) as f:
    for line in f:
        name, before, after = line.split("\t")
        overflows[name] = int(after) - int(before)

warm = "not reported"
with open(os.path.join(out, "mock.err")) as f:
    for line in f:
        if line.startswith("warm:"):
            warm = line.strip()[len("warm:"):].strip()

def row(name, r):
    t = r["timeline_ms"]
    cpu = r["cpu_ms"] or {"user": 0, "system": 0}
    slow = r["slowest"][0] if r["slowest"] else None
    before, after = ticks[name]
    pages = sum(int(op.get("pages", 0)) for op in r.get("operations", []))
    return {
        "wall": t["total"], "collection": t["collection"], "commit": t["commit"],
        "requests": r["totals"]["requests"], "retries": r["totals"]["retries"],
        "rows": r["totals"]["rows"], "failed": r["totals"]["failed"],
        "cpu": (cpu["user"] + cpu["system"]) / 1000.0,
        "mock_cpu": (after - before) / clk_tck,
        "pages": pages,
        "conns": conns[name],
        "slowest": (f'{slow["service"]}.{slow["operation"]} in {slow["region"]}, '
                    f'{slow["pages"]} pages, {slow["ms"]} ms') if slow else "-",
        "status": r["status"],
    }

rows = [row(f"run{i}", load(f"run{i}.json")) for i in range(1, runs + 1)]
nodb = row("nodb", load("nodb.json"))
h = host()
cap = f", every page capped at {page_cap} items" if page_cap else ""
print(f"Scenario: {scenario}")
print(f"Host: {h['cpu']}, {h['nproc']} vCPU, {h['memory']} RAM, {h['kernel']}")
print(f"Workload: {resources} resources over {regions} regions, latency {latency} +/- {jitter} ms, TLS, PostgreSQL 16 (unix socket){cap}")
print(f"Mock warm-up: {warm}")
print()
print("| run | status | wall ms | collection ms | commit ms | requests | connections | pages | retries | rows | CPU s | mock CPU s | slowest chain |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for i, r in enumerate(rows, 1):
    print(f"| {i} | {r['status']} | {r['wall']} | {r['collection']} | {r['commit']} | {r['requests']} | {r['conns']} | {r['pages']} | {r['retries']} | {r['rows']} | {r['cpu']:.2f} | {r['mock_cpu']:.2f} | {r['slowest']} |")
med = lambda k: statistics.median(r[k] for r in rows)
print(f"| median | | {med('wall'):.0f} | {med('collection'):.0f} | {med('commit'):.0f} | {med('requests'):.0f} | {med('conns'):.0f} | {med('pages'):.0f} | {med('retries'):.0f} | {med('rows'):.0f} | {med('cpu'):.2f} | {med('mock_cpu'):.2f} | |")
print()
print(f"Accept delay: {ACCEPT_DELAY} ms per new connection")
print("ListenOverflows per sweep: " + ", ".join(f"{k} {v}" for k, v in overflows.items()))
print(f"--no-db run: status {nodb['status']}, wall {nodb['wall']} ms, collection {nodb['collection']} ms, requests {nodb['requests']}, connections {nodb['conns']}, pages {nodb['pages']}, rows {nodb['rows']}, CPU {nodb['cpu']:.2f} s, mock CPU {nodb['mock_cpu']:.2f} s, slowest {nodb['slowest']}")
PY
echo "results: $OUT" >&2
