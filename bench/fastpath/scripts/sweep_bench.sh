#!/usr/bin/env bash
# fastsweep benchmark: one account, every region, 10,000 resources, simulated 50 +/- 20 ms
# latency per call, TLS on, a private PostgreSQL 16 cluster on a unix socket.
#
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/sweep_bench.sh
#
# Knobs (environment): RUNS (5), RESOURCES (10000), REGIONS (17), LATENCY_MS (50),
# JITTER_MS (20), MOCK_CPU (1: CPU the mock is pinned to, empty for none), OUT (results dir).
# The mock is loopback and its latency is simulated: see bench/fastpath/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${FASTPATH_MODELS:?set FASTPATH_MODELS to the models directory}"
RUNS=${RUNS:-5}
RESOURCES=${RESOURCES:-10000}
REGIONS=${REGIONS:-17}
LATENCY_MS=${LATENCY_MS:-50}
JITTER_MS=${JITTER_MS:-20}
MOCK_CPU=${MOCK_CPU-1}
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
PG_PORT=${PG_PORT:-55433}
MOCK_PORT=${MOCK_PORT:-18443}
OUT=${OUT:-$(mktemp -d /tmp/fastsweep-results.XXXXXX)}
mkdir -p "$OUT"
WORK=$(mktemp -d /tmp/fastsweep-bench.XXXXXX)
SOCK=$WORK/sock
AS=()
if [ "$(id -u)" = 0 ]; then AS=(runuser -u nobody --); fi
PIN=()
if [ -n "$MOCK_CPU" ] && command -v taskset >/dev/null; then PIN=(taskset -c "$MOCK_CPU"); fi

cargo build --release -q -p sweep -p mockserver
SWEEP=./target/release/fastsweep
MOCK=./target/release/mockserver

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

# Mock: TLS, the requested scale, latency and no faults.
"${PIN[@]}" "$MOCK" synth --models "$FASTPATH_MODELS" --listen "127.0.0.1:$MOCK_PORT" \
  --cert-out "$WORK/ca.pem" --resources "$RESOURCES" --regions-count "$REGIONS" \
  --latency-ms "$LATENCY_MS" --jitter-ms "$JITTER_MS" --stats \
  >"$OUT/mock.out" 2>"$OUT/mock.err" &
MOCK_PID=$!
for _ in $(seq 300); do grep -q listening "$OUT/mock.out" 2>/dev/null && break; sleep 0.1; done
grep -q listening "$OUT/mock.out" || { echo "mock did not start; see $OUT/mock.err" >&2; exit 1; }

export AWS_ACCESS_KEY_ID=AKIDBENCHEXAMPLE AWS_SECRET_ACCESS_KEY=bench-not-a-real-secret
unset AWS_SESSION_TOKEN
SWEEP_ARGS=(--endpoint-override "https://127.0.0.1:$MOCK_PORT" --ca-file "$WORK/ca.pem")

for i in $(seq "$RUNS"); do
  rc=0
  FASTSWEEP_DATABASE_URL="$DB" "$SWEEP" "${SWEEP_ARGS[@]}" --json-report "$OUT/run$i.json" \
    >"$OUT/run$i.txt" 2>&1 || rc=$?
  echo "run $i: exit $rc" >&2
  [ "$rc" = 0 ] || exit "$rc"
done
"$SWEEP" "${SWEEP_ARGS[@]}" --no-db --json-report "$OUT/nodb.json" >"$OUT/nodb.txt" 2>&1 || true

python3 -I - "$OUT" "$RUNS" "$RESOURCES" "$REGIONS" "$LATENCY_MS" "$JITTER_MS" <<'PY'
import json, os, statistics, subprocess, sys

out, runs, resources, regions, latency, jitter = sys.argv[1], int(sys.argv[2]), *map(int, sys.argv[3:])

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

def row(r):
    t = r["timeline_ms"]
    cpu = r["cpu_ms"] or {"user": 0, "system": 0}
    slow = r["slowest"][0] if r["slowest"] else None
    return {
        "wall": t["total"], "collection": t["collection"], "commit": t["commit"],
        "requests": r["totals"]["requests"], "retries": r["totals"]["retries"],
        "rows": r["totals"]["rows"], "failed": r["totals"]["failed"],
        "cpu": (cpu["user"] + cpu["system"]) / 1000.0,
        "slowest": f'{slow["service"]}.{slow["operation"]} in {slow["region"]} {slow["ms"]} ms' if slow else "-",
        "status": r["status"],
    }

rows = [row(load(f"run{i}.json")) for i in range(1, runs + 1)]
nodb = row(load("nodb.json"))
h = host()
print(f"Host: {h['cpu']}, {h['nproc']} vCPU, {h['memory']} RAM, {h['kernel']}")
print(f"Workload: {resources} resources over {regions} regions, latency {latency} +/- {jitter} ms, TLS, PostgreSQL 16 (unix socket)")
print()
print("| run | status | wall ms | collection ms | commit ms | requests | retries | rows | CPU s | slowest chain |")
print("|---|---|---|---|---|---|---|---|---|---|")
for i, r in enumerate(rows, 1):
    print(f"| {i} | {r['status']} | {r['wall']} | {r['collection']} | {r['commit']} | {r['requests']} | {r['retries']} | {r['rows']} | {r['cpu']:.2f} | {r['slowest']} |")
med = lambda k: statistics.median(r[k] for r in rows)
print(f"| median | | {med('wall'):.0f} | {med('collection'):.0f} | {med('commit'):.0f} | {med('requests'):.0f} | {med('retries'):.0f} | {med('rows'):.0f} | {med('cpu'):.2f} | |")
print()
print(f"--no-db run: status {nodb['status']}, wall {nodb['wall']} ms, collection {nodb['collection']} ms, requests {nodb['requests']}, rows {nodb['rows']}, CPU {nodb['cpu']:.2f} s, slowest {nodb['slowest']}")
PY
echo "results: $OUT" >&2
