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

cargo run --quiet --locked --offline --manifest-path scripts/summary/Cargo.toml -- sweep \
  "$OUT" "$RUNS" "$RESOURCES" "$REGIONS" "$LATENCY_MS" "$JITTER_MS" "$SCENARIO" "$PAGE_CAP" \
  "$(getconf CLK_TCK)" "$ACCEPT_DELAY_MS" "$PARTIAL_POLICY" "$PG_VERSION"
echo "results: $OUT" >&2
