#!/usr/bin/env bash
# fastsweep benchmark: one account, every region, simulated 50 +/- 20 ms latency per call,
# TLS on, a private PostgreSQL 16 cluster on a unix socket. MOCK_MODE=warm prebuilds every
# mock response before listening; MOCK_MODE=cold starts with an empty response cache and
# starts a fresh mock for each measured sweep.
#
#   FASTPATH_MODELS=<api-models-aws>/models ./scripts/sweep_bench.sh
#   FASTPATH_MODELS=... SCENARIO=deep RUNS=3 ./scripts/sweep_bench.sh
#
# SCENARIO selects the workload:
#   default  10,000 resources, the model's own page sizes (~700 requests); one sweep per run
#   bigaccount about 20,000 resources in 17 regions at the model's page sizes, no page cap. Region
#            0 is hot: 6,000 instances (1000 per page), 5,000 log groups, 3,000 SSM parameters and
#            2,000 Lambda functions. Latency 80 +/- 30 ms. Two sweeps per run, as in deep.
#   deep     100,000 resources in 5 regions, every page capped at 100 items (--page-cap 100):
#            ~1200 pages, 28 chains of 20 or more pages, the deepest 59. (At 17 regions the
#            same resources split into 673 chains and no chain is deeper than 17 pages.)
#            Two sweeps per run: the first is not recorded and gives the second the learned
#            page counts that shard the deep chains; the second is the measured one.
# Knobs (environment): SCENARIO (default), RUNS (5 for default, 3 for deep), RESOURCES, REGIONS
# and PAGE_CAP (set by SCENARIO; PAGE_CAP= empty for none), PRIME_SWEEPS (0 for default, 1 for
# deep and bigaccount: unrecorded sweeps before each measured one), HOT_ITEMS (set by SCENARIO
# for bigaccount), MOCK_MODE (warm or cold; warm is the compatibility default), SHARD_PAGES
# (unset: the sweep's default;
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
MOCK_MODE=${MOCK_MODE:-warm}
MOCK_CPU=${MOCK_CPU-1}
PARTIAL_POLICY=${PARTIAL_POLICY:-fail}
case "$MOCK_MODE" in
  cold|warm) ;;
  *) echo "MOCK_MODE must be cold or warm, not '$MOCK_MODE'" >&2; exit 2 ;;
esac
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
MOCK_SETUP="$OUT/mock_setup.jsonl"
: > "$MOCK_SETUP"
: > "$OUT/mock.out"
: > "$OUT/mock.err"
printf '{"mode":"%s","response_cache":"%s","database_cache":"same PostgreSQL cluster and inventory state are reused across runs; OS page cache is not reset","client_cache":"a fresh sweep process is used for each invocation; kernel connection and TLS caches may persist","timer_scope":"per-run JSON timeline excludes mock startup; cold response generation is included in sweep requests; warm prebuild happens before listening"}\n' \
  "$MOCK_MODE" "$([[ "$MOCK_MODE" == cold ]] && echo empty-before-each-measured-sweep || echo prebuilt-before-listen)" \
  > "$OUT/mock_mode.json"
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

# Mock: TLS, the requested scale, latency and no faults. Warm mode prebuilds
# before listening; cold mode starts with an empty cache for every measured run.
MOCK_EXTRA=()
if [ -n "$PAGE_CAP" ]; then MOCK_EXTRA=(--page-cap "$PAGE_CAP"); fi
if [ -n "$HOT_ITEMS" ]; then MOCK_EXTRA+=(--hot-region 0 --hot-items "$HOT_ITEMS"); fi
if [ -n "${THROTTLE_MODEL:-}" ]; then MOCK_EXTRA+=(--throttle-model "$THROTTLE_MODEL"); fi
if [ -n "${THROTTLE_BUCKETS:-}" ]; then
  read -r -a THROTTLE_BUCKET_ARGS <<< "$THROTTLE_BUCKETS"
  for b in "${THROTTLE_BUCKET_ARGS[@]}"; do MOCK_EXTRA+=(--throttle-bucket "$b"); done
fi
MOCK_ARGS=(synth --models "$FASTPATH_MODELS" --listen "127.0.0.1:$MOCK_PORT" \
  --cert-out "$WORK/ca.pem" --resources "$RESOURCES" --regions-count "$REGIONS" \
  --latency-ms "$LATENCY_MS" --jitter-ms "$JITTER_MS" --accept-delay-ms "$ACCEPT_DELAY_MS" \
  --stats --expected-out "$WORK/expected.json" "${MOCK_EXTRA[@]}")
fixture_saved=0
mock_stop() {
  if [ -n "$MOCK_PID" ]; then
    kill "$MOCK_PID" 2>/dev/null || true
    wait "$MOCK_PID" 2>/dev/null || true
    MOCK_PID=
  fi
}
mock_start() {
  local name=$1 start_ms end_ms startup_ms entries misses prebuild warm_arg=()
  local stdout="$OUT/mock_${name}.out" stderr="$OUT/mock_${name}.err" stats
  if [ "$MOCK_MODE" = warm ]; then warm_arg=(--warm); fi
  start_ms=$(date +%s%3N)
  "${PIN[@]}" "$MOCK" "${MOCK_ARGS[@]}" "${warm_arg[@]}" >"$stdout" 2>"$stderr" &
  MOCK_PID=$!
  # Warm response generation runs before the listener opens; allow up to two minutes.
  for _ in $(seq 1200); do grep -q listening "$stdout" 2>/dev/null && break; sleep 0.1; done
  grep -q listening "$stdout" || { echo "mock $name did not start; see $stderr" >&2; exit 1; }
  end_ms=$(date +%s%3N)
  startup_ms=$((end_ms - start_ms))
  # Keep the mock's own expected rows. Cold restarts must serve the same fixture.
  if [ "$fixture_saved" = 0 ]; then
    cp "$WORK/expected.json" "$OUT/expected.json"
    fixture_saved=1
  else
    cmp "$WORK/expected.json" "$OUT/expected.json"
  fi
  stats=$(curl -fsS --max-time 10 --cacert "$WORK/ca.pem" "https://127.0.0.1:$MOCK_PORT/__stats")
  read -r entries misses < <(python3 -c 'import json,sys; c=json.load(sys.stdin)["cache"]; print(c["entries"], c["misses"])' <<<"$stats")
  if [ "$MOCK_MODE" = cold ] && { [ "$entries" != 0 ] || [ "$misses" != 0 ]; }; then
    echo "cold mock $name started with populated response cache ($entries entries, $misses misses)" >&2
    exit 1
  fi
  if [ "$MOCK_MODE" = warm ] && [ "$entries" -eq 0 ]; then
    echo "warm mock did not prebuild any responses" >&2
    exit 1
  fi
  prebuild=$(grep '^warm:' "$stderr" | tail -n 1 || true)
  cat "$stdout" >> "$OUT/mock.out"
  cat "$stderr" >> "$OUT/mock.err"
  python3 - "$MOCK_SETUP" "$name" "$MOCK_MODE" "$startup_ms" "$entries" "$misses" "$prebuild" <<'PY'
import json, sys
path, instance, mode, startup, entries, misses, prebuild = sys.argv[1:]
row = {
    "instance": instance,
    "mode": mode,
    "startup_ms": int(startup),
    "cache_entries_before": int(entries),
    "cache_misses_before": int(misses),
    "prebuild": prebuild or "none",
}
with open(path, "a", encoding="utf-8") as out:
    out.write(json.dumps(row, separators=(",", ":")) + "\n")
PY
}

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

if [ "$MOCK_MODE" = warm ]; then mock_start shared_warm; fi
for i in $(seq "$RUNS"); do
  rc=0
  if [ "$MOCK_MODE" = cold ] && [ "$PRIME_SWEEPS" -gt 0 ]; then
    mock_start "run${i}_prime"
  fi
  for ((prime = 0; prime < PRIME_SWEEPS; prime++)); do
    prc=0
    FASTSWEEP_DATABASE_URL="$DB" "$SWEEP" "${SWEEP_ARGS[@]}" >"$OUT/prime$i.txt" 2>&1 || prc=$?
    if [ "$prc" = 3 ] && [ "$PARTIAL_POLICY" = fail ]; then
      echo "priming sweep $i is partial (exit 3); PARTIAL_POLICY=fail" >&2
      exit 1
    fi
    [ "$prc" = 0 ] || [ "$prc" = 3 ] \
      || { echo "priming sweep failed in run $i; see $OUT/prime$i.txt" >&2; exit 1; }
  done
  if [ "$MOCK_MODE" = cold ]; then
    mock_stop
    mock_start "run${i}_measured"
  fi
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
  if [ "$MOCK_MODE" = cold ]; then mock_stop; fi
done
if [ "$MOCK_MODE" = cold ]; then mock_start nodb; fi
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

cargo run --quiet --locked --offline --manifest-path scripts/summary/Cargo.toml -- sweep \
  "$OUT" "$RUNS" "$RESOURCES" "$REGIONS" "$LATENCY_MS" "$JITTER_MS" "$SCENARIO" "$PAGE_CAP" \
  "$(getconf CLK_TCK)" "$ACCEPT_DELAY_MS" "$PARTIAL_POLICY" "$PG_VERSION"
echo "results: $OUT" >&2
