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
# overrides (--throttle-bucket). To model an SSM high-throughput account on the mock side, use
# THROTTLE_BUCKETS="ssm:DescribeParameters=100/100". The sweep still starts its SSM lane at 10 TPS.
# ADAPTIVE_NAME_SHARDS=1 passes --adaptive-name-shards to the sweep.
# PARTIAL_POLICY=fail (default) rejects partial sweeps; set =allow explicitly to measure them.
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
PARTIAL_POLICY=${PARTIAL_POLICY:-fail}
case "$PARTIAL_POLICY" in
  allow|fail) ;;
  *) echo "PARTIAL_POLICY must be allow or fail, not '$PARTIAL_POLICY'" >&2; exit 2 ;;
esac
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
PG_VERSION=$("$PGBIN/postgres" --version | sed 's/^postgres (PostgreSQL) //')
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
if [ -n "${THROTTLE_BUCKETS:-}" ]; then
  read -r -a THROTTLE_BUCKET_ARGS <<< "$THROTTLE_BUCKETS"
  for b in "${THROTTLE_BUCKET_ARGS[@]}"; do MOCK_EXTRA+=(--throttle-bucket "$b"); done
fi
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
EXIT_CODES="$OUT/exit_codes.tsv"
: > "$EXIT_CODES"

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
    if [ "$prc" = 3 ] && [ "$PARTIAL_POLICY" = fail ]; then
      echo "priming sweep $i is partial (exit 3); PARTIAL_POLICY=fail" >&2
      exit 1
    fi
    [ "$prc" = 0 ] || [ "$prc" = 3 ] \
      || { echo "priming sweep failed in run $i; see $OUT/prime$i.txt" >&2; exit 1; }
  done
  curl -fsS --max-time 10 --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" > "$OUT/stats_before_run$i.json"
  before=$(mock_ticks)
  ov_before=$(listen_overflows)
  FASTSWEEP_DATABASE_URL="$DB" "$SWEEP" "${SWEEP_ARGS[@]}" --json-report "$OUT/run$i.json" \
    >"$OUT/run$i.txt" 2>&1 || rc=$?
  after=$(mock_ticks)
  printf '%s\t%s\t%s\n' "run$i" "$before" "$after" >> "$MOCK_TICKS"
  printf '%s\t%s\t%s\n' "run$i" "$ov_before" "$(listen_overflows)" >> "$OVERFLOWS"
  curl -fsS --max-time 10 --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" > "$OUT/stats_run$i.json"
  printf '%s\t%s\n' "run$i" "$rc" >> "$EXIT_CODES"
  echo "run $i: exit $rc" >&2
  if [ "$rc" = 3 ] && [ "$PARTIAL_POLICY" = fail ]; then
    echo "run $i is partial (exit 3); PARTIAL_POLICY=fail" >&2
    echo "per-run JSON preserved at $OUT/run$i.json" >&2
    exit 1
  fi
  [ "$rc" = 0 ] || [ "$rc" = 3 ] || exit "$rc"
done
curl -fsS --max-time 10 --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" > "$OUT/stats_before_nodb.json"
before=$(mock_ticks)
ov_before=$(listen_overflows)
no_db_rc=0
"$SWEEP" "${SWEEP_ARGS[@]}" --no-db --json-report "$OUT/nodb.json" >"$OUT/nodb.txt" 2>&1 || no_db_rc=$?
printf '%s\t%s\t%s\n' "nodb" "$before" "$(mock_ticks)" >> "$MOCK_TICKS"
printf '%s\t%s\t%s\n' "nodb" "$ov_before" "$(listen_overflows)" >> "$OVERFLOWS"
curl -fsS --max-time 10 --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats" > "$OUT/stats_nodb.json"
printf '%s\t%s\n' "nodb" "$no_db_rc" >> "$EXIT_CODES"
echo "no-db run: exit $no_db_rc" >&2
if [ "$no_db_rc" = 3 ] && [ "$PARTIAL_POLICY" = fail ]; then
  echo "no-db run is partial (exit 3); PARTIAL_POLICY=fail" >&2
  exit 1
fi
[ "$no_db_rc" = 0 ] || [ "$no_db_rc" = 3 ] || exit "$no_db_rc"

python3 -I - "$OUT" "$RUNS" "$RESOURCES" "$REGIONS" "$LATENCY_MS" "$JITTER_MS" "$SCENARIO" "$PAGE_CAP" "$(getconf CLK_TCK)" "$ACCEPT_DELAY_MS" "$PARTIAL_POLICY" "$PG_VERSION" <<'PY'
import json, os, re, statistics, subprocess, sys

out = sys.argv[1]
runs, resources, regions, latency, jitter = map(int, sys.argv[2:7])
scenario, page_cap, clk_tck = sys.argv[7], sys.argv[8], int(sys.argv[9])
ACCEPT_DELAY = sys.argv[10]
PARTIAL_POLICY = sys.argv[11]
PG_VERSION = sys.argv[12]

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

def throttle_delta(name):
    before = load(f"stats_before_{name}.json")
    after = load(f"stats_{name}.json")
    for label, value in (("before", before), ("after", after)):
        if not isinstance(value, dict) or not isinstance(value.get("throttle"), dict):
            raise SystemExit(f"{name}: invalid {label} stats response (missing throttle object)")
        throttle = value["throttle"]
        if not isinstance(throttle.get("throttled_by_scope"), dict) or not isinstance(throttle.get("buckets"), dict):
            raise SystemExit(f"{name}: invalid {label} stats response (missing throttle counters)")
    def uint(value, label):
        if type(value) is not int or value < 0:
            raise SystemExit(f"{name}: invalid {label} counter")
        return value

    if "connections" not in before or "connections" not in after:
        raise SystemExit(f"{name}: stats response is missing connections")
    # Both snapshots include their own stats request; subtract exactly the after probe.
    connections = uint(after["connections"], "after connections") - uint(before["connections"], "before connections") - 1
    if connections < 0:
        raise SystemExit(f"{name}: connection counter decreased or had no probe increment")
    bt, at = before["throttle"], after["throttle"]
    scope_keys = set(bt["throttled_by_scope"]) | set(at["throttled_by_scope"])
    throttled = 0
    for key in scope_keys:
        if key not in at["throttled_by_scope"]:
            raise SystemExit(f"{name}: throttled_by_scope counter disappeared for {key!r}")
        old = uint(bt["throttled_by_scope"].get(key, 0), f"before throttled_by_scope {key!r}")
        new = uint(at["throttled_by_scope"][key], f"after throttled_by_scope {key!r}")
        if new < old:
            raise SystemExit(f"{name}: decreasing throttled_by_scope counter for {key!r}")
        throttled += new - old
    admitted = 0
    bucket_keys = set(bt["buckets"]) | set(at["buckets"])
    for key in bucket_keys:
        if key not in at["buckets"]:
            raise SystemExit(f"{name}: bucket counter disappeared for {key!r}")
        old, new = bt["buckets"].get(key, {}), at["buckets"][key]
        if not isinstance(old, dict) or not isinstance(new, dict):
            raise SystemExit(f"{name}: invalid bucket counter for {key!r}")
        for field in ("admitted", "throttled"):
            if (key in bt["buckets"] and field not in old) or field not in new:
                raise SystemExit(f"{name}: missing {field} bucket counter for {key!r}")
            old_value = uint(old.get(field, 0), f"before {field} bucket {key!r}")
            new_value = uint(new[field], f"after {field} bucket {key!r}")
            if new_value < old_value:
                raise SystemExit(f"{name}: decreasing {field} bucket counter for {key!r}")
            if field == "admitted":
                admitted += new_value - old_value
    return {"connections": connections, "admitted": admitted, "throttled": throttled}

ticks = {}
with open(os.path.join(out, "mock_ticks.tsv")) as f:
    for line in f:
        name, before, after = line.split("\t")
        ticks[name] = (int(before), int(after))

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
    stats = throttle_delta(name)
    pages = sum(int(op.get("pages", 0)) for op in r.get("operations", []))
    return {
        "wall": t["total"], "collection": t["collection"], "commit": t["commit"],
        "requests": r["totals"]["requests"], "retries": r["totals"]["retries"],
        "rows": r["totals"]["rows"], "failed": r["totals"]["failed"],
        "cpu": (cpu["user"] + cpu["system"]) / 1000.0,
        "mock_cpu": (after - before) / clk_tck,
        "pages": pages,
        "conns": stats["connections"],
        "throttle": stats,
        "slowest": (f'{slow["service"]}.{slow["operation"]} in {slow["region"]}, '
                    f'{slow["pages"]} pages, {slow["ms"]} ms') if slow else "-",
        "status": r["status"],
    }

rows = [row(f"run{i}", load(f"run{i}.json")) for i in range(1, runs + 1)]
exit_codes = {}
with open(os.path.join(out, "exit_codes.tsv")) as f:
    for line in f:
        name, code = line.rstrip("\n").split("\t")
        exit_codes[name] = int(code)
for i, r in enumerate(rows, 1):
    name = f"run{i}"
    if r["status"] not in ("complete", "partial"):
        raise SystemExit(f"{name}: unexpected JSON report status {r['status']!r}")
    if name not in exit_codes or (exit_codes[name] == 0) != (r["status"] == "complete"):
        raise SystemExit(f"{name}: JSON status {r['status']!r} disagrees with exit code {exit_codes.get(name)!r}")
    if r["status"] == "partial" and PARTIAL_POLICY == "fail":
        raise SystemExit(f"{name}: partial report under PARTIAL_POLICY=fail")
nodb = row("nodb", load("nodb.json"))
if nodb["status"] not in ("complete", "partial"):
    raise SystemExit(f"nodb: unexpected JSON report status {nodb['status']!r}")
if "nodb" not in exit_codes or (exit_codes["nodb"] == 0) != (nodb["status"] == "complete"):
    raise SystemExit(f"nodb: JSON status {nodb['status']!r} disagrees with exit code {exit_codes.get('nodb')!r}")
if nodb["status"] == "partial" and PARTIAL_POLICY == "fail":
    raise SystemExit("nodb: partial report under PARTIAL_POLICY=fail")
h = host()
cap = f", every page capped at {page_cap} items" if page_cap else ""
print(f"Scenario: {scenario}")
print(f"Host: {h['cpu']}, {h['nproc']} vCPU, {h['memory']} RAM, {h['kernel']}")
print(f"Workload: {resources} resources over {regions} regions, latency {latency} +/- {jitter} ms, TLS, PostgreSQL {PG_VERSION} (unix socket){cap}")
print(f"Mock warm-up: {warm}")
print()
print(f"Partial policy: {PARTIAL_POLICY}")
print("| run | status | wall ms | collection ms | commit ms | requests | connections | pages | retries | rows | throttle admitted | throttle limited | CPU s | mock CPU s | slowest chain |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for i, r in enumerate(rows, 1):
    print(f"| {i} | {r['status']} | {r['wall']} | {r['collection']} | {r['commit']} | {r['requests']} | {r['conns']} | {r['pages']} | {r['retries']} | {r['rows']} | {r['throttle']['admitted']} | {r['throttle']['throttled']} | {r['cpu']:.2f} | {r['mock_cpu']:.2f} | {r['slowest']} |")
for label, group in (("full median", [r for r in rows if r["status"] == "complete"]),
                     ("partial median", [r for r in rows if r["status"] == "partial"])):
    if group:
        med = lambda k: statistics.median(r[k] for r in group)
        print(f"{label}: wall={med('wall'):.0f} ms collection={med('collection'):.0f} ms commit={med('commit'):.0f} ms requests={med('requests'):.0f} connections={med('conns'):.0f} pages={med('pages'):.0f} retries={med('retries'):.0f} rows={med('rows'):.0f} CPU={med('cpu'):.2f} s mock_CPU={med('mock_cpu'):.2f} s")
print()
print(f"Accept delay: {ACCEPT_DELAY} ms per new connection")
print("ListenOverflows per sweep: " + ", ".join(f"{k} {v}" for k, v in overflows.items()))
print(f"--no-db run: status {nodb['status']}, wall {nodb['wall']} ms, collection {nodb['collection']} ms, requests {nodb['requests']}, connections {nodb['conns']}, pages {nodb['pages']}, rows {nodb['rows']}, CPU {nodb['cpu']:.2f} s, mock CPU {nodb['mock_cpu']:.2f} s, slowest {nodb['slowest']}")
PY
echo "results: $OUT" >&2
