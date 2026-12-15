#!/usr/bin/env bash
set -euo pipefail
umask 077
export LC_ALL=C
if [[ $# != 4 || $EUID == 0 || -z $4 ]]; then
  printf 'Usage: %s <collector-binary> <benchmark-root> <run-label> <AWS-profile>\n' "$0" >&2
  exit 2
fi
bin=$(realpath -e -- "$1")
label=$3
profile=$4
[[ -x $bin && -f $bin && $label =~ ^[a-zA-Z0-9][a-zA-Z0-9_-]{0,62}$ ]] || exit 2
ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
mkdir -p -- "$2"
D=$(realpath -e -- "$2")
[[ $D =~ ^/[a-zA-Z0-9_./-]+$ && -O $D && ! -L $2 && ! -L $D/socket ]] || exit 2
out="$D/$label"
unit="inventory-cold-$label"
if [[ $(cut -d: -f3 /proc/self/cgroup) != */"$unit".scope ]]; then
  exec systemd-run --user --scope --quiet --unit="$unit" -p MemoryMax=16G -p MemorySwapMax=0 \
    /usr/bin/bash "$ROOT/scripts/bench-cold-linux.sh" "$bin" "$D" "$label" "$profile"
fi
mkdir -p -- "$D/socket"
[[ -O $D/socket && $(stat -c %a "$D/socket") == 700 ]] || exit 2
exec 9<"$D/socket"
flock -nx 9 || { echo 'Benchmark root busy' >&2; exit 1; }
mkdir "$out"
cd "$ROOT"
export AWS_EC2_METADATA_DISABLED=true AWS_IGNORE_CONFIGURED_ENDPOINT_URLS=true INVENTORY_BENCH_REPORT_WRITER_SYNC_COMMIT=1
unset INVENTORY_EMULATOR_BINARY INVENTORY_FALKOR_MODULE INVENTORY_REDIS_SERVER
unset PGHOSTADDR PGSERVICE PGSERVICEFILE PGOPTIONS
export SYSTEMD_NSS_RESOLVE_CACHE=false
instrument=()
if [[ ${COLD12_PERF:-0} == 1 ]]; then
  instrument=(perf record -q --all-user --user-callchains -e cycles:u -F 299 --call-graph dwarf,8192 -o "$out/client.data" --)
fi
export PGHOST="$D/socket" PGUSER=inventory PGPORT=5432
data="$out/pg"
initdb -D "$data" -U inventory --auth-local=trust --auth-host=reject --encoding=UTF8 --locale=C >"$out/init.log"
cat >>"$data/postgresql.conf" <<CONF
listen_addresses = ''
unix_socket_directories = '$D/socket'
wal_keep_size = 512MB
max_locks_per_transaction = 1024
synchronous_commit = on
fsync = on
full_page_writes = on
shared_preload_libraries = 'pg_stat_statements,auto_explain'
pg_stat_statements.track = all
pg_stat_statements.track_planning = on
track_io_timing = on
track_wal_io_timing = on
track_commit_timestamp = on
log_lock_waits = on
deadlock_timeout = 50ms
log_checkpoints = on
log_min_duration_statement = 100ms
log_parameter_max_length = 0
auto_explain.log_min_duration = -1
CONF
shutdown() {
  if test -e "$data/postmaster.pid"; then pg_ctl -D "$data" -m fast -w -t 180 stop >/dev/null; fi
}
finish() {
  if [[ -n ${sampler:-} ]]; then
    touch "$out/finished"
    wait "$sampler" || true
  fi
  if [[ -n ${cli:-} ]]; then
    kill -TERM -- "-$cli" 2>/dev/null || true
    wait "$cli" || true
  fi
  shutdown
}
trap finish EXIT
trap "exit 130" INT TERM HUP
taskset -c 0-3 pg_ctl -D "$data" -l "$out/postgres.log" -w start >/dev/null
pgpid=$(head -1 "$data/postmaster.pid")
cg=$(cut -d: -f3 /proc/"$pgpid"/cgroup)
cgfs=/sys/fs/cgroup$cg
case "$cg" in */"$unit".scope) ;; *) echo "PostgreSQL is not in the run scope: $cg"; exit 6 ;; esac
test "$(cat "$cgfs/memory.max")" = 17179869184
test "$(cat "$cgfs/memory.swap.max")" = 0
db=sweep
createdb "$db"
export INVENTORY_SWEEP_DATABASE="postgresql://inventory@localhost/$db?host=$D/socket&sslmode=disable"
nstat -az >"$out/nstat-before.txt"
iface=$(ip route get 1.1.1.1 | sed -n 's/.* dev \([^ ]*\).*/\1/p')
tx0=$(cat "/sys/class/net/$iface/statistics/tx_bytes")
rx0=$(cat "/sys/class/net/$iface/statistics/rx_bytes")
t0=$EPOCHREALTIME
(
  test "$(cut -d: -f3 /proc/self/cgroup)" = "$cg"
  exec setsid taskset -c 0-3 env NO_COLOR=1 "${instrument[@]}" /usr/bin/time -f 'client_wall_s=%e client_user_s=%U client_sys_s=%S client_peak_rss_kb=%M' -o "$out/time.txt" "$bin" sweep --profile "$profile"
) >"$out/cli.log" 2>"$out/cli.err" &
cli=$!
(
  while [[ ! -e "$out/finished" ]]; do
    n=$(psql -XqAt -d "$db" -c "select count(*) from inventory.resources" 2>/dev/null || true)
    echo "$EPOCHREALTIME ${n:-0} $(cat "/sys/class/net/$iface/statistics/tx_bytes")"
    sleep 0.2
  done
) >"$out/samples.txt" &
sampler=$!
rc=0
wait "$cli" || rc=$?
t1=$EPOCHREALTIME
unset cli
touch "$out/finished"
wait "$sampler"
unset sampler
nstat -az >"$out/nstat-after.txt"
tx1=$(cat "/sys/class/net/$iface/statistics/tx_bytes")
rx1=$(cat "/sys/class/net/$iface/statistics/rx_bytes")
cpu=$(awk '$1 == "usage_usec" { printf "%.1f", $2 / 1e6 }' "$cgfs/cpu.stat")
if ! final=$(psql -XqAt -d "$db" -c "select count(*) from inventory.resources"); then
  cat "$out/time.txt" >&2
  if ((rc != 0)); then exit "$rc"; fi
  exit 1
fi
versions=$(psql -XqAt -v ON_ERROR_STOP=1 -d "$db" -c "
  select 'final_versions_by_12s=' || count(*) filter (where seconds <= 12)
      || ' last_resource_commit_s=' || round(max(seconds), 3)
      || ' undated_versions=' || count(*) filter (where seconds is null)
  from (select extract(epoch from pg_xact_commit_timestamp(xmin)) - $t0 as seconds
        from inventory.resources) versions")
printf '%s %s %s\n' "$t1" "$final" "$tx1" >>"$out/samples.txt"
settled=$(psql -XqAt -v ON_ERROR_STOP=1 -d "$db" -c "
  select 'last_scope_commit_s=' || round(extract(epoch from max(pg_xact_commit_timestamp(xmin))) - $t0,3)
      || ' scopes_by_12s=' || count(*) filter (where extract(epoch from pg_xact_commit_timestamp(xmin)) - $t0 <= 12)
      || ' last_sweep_commit_s=' || (select round(extract(epoch from max(pg_xact_commit_timestamp(xmin))) - $t0,3) from inventory.sweeps)
  from inventory.scope_outcomes")
psql -XqAt -v ON_ERROR_STOP=1 -d "$db" -c "
  select kind,count(*),count(*) filter (where extract(epoch from pg_xact_commit_timestamp(xmin)) - $t0 <= 12),
         round(extract(epoch from max(pg_xact_commit_timestamp(xmin))) - $t0,3),
         md5(string_agg(md5(row(account,region,id)::text),'' order by account,region,id)),
         md5(string_agg(encode(content_hash,'hex'),'' order by account,region,id))
  from inventory.resources group by kind order by kind" >"$out/kinds.txt"
shutdown
taskset -c 0-3 pg_ctl -D "$data" -l "$out/postgres.log" -o "-c default_transaction_read_only=on" -w start >/dev/null
after=$(psql -XqAt -d "$db" -c "select count(*) from inventory.resources")
shutdown
{
  echo "label=$label bin=$bin dial_rate=${INVENTORY_DIAL_RATE:-adaptive} uring=${INVENTORY_URING:-0} systemd_nss_resolve_cache=$SYSTEMD_NSS_RESOLVE_CACHE perf=${COLD12_PERF:-0}"
  awk -v t0="$t0" -v t1="$t1" -v rc="$rc" 'BEGIN { printf "cli_exit_code=%s cli_exit_s=%.2f\n", rc, t1 - t0 }'
  echo "rows_final=$final rows_after_restart=$after"
  echo "$versions"
  echo "$settled"
  awk -v t0="$t0" -v final="$final" '
    { t = $1 - t0; n = $2
      if (t <= 12) at12 = n
      if (!h && n >= final * 0.5) h = t
      if (!n9 && n >= final * 0.9) n9 = t
      if (!n99 && n >= final * 0.99) n99 = t
      if (!all && n >= final) all = t
      if (n > 0 && !first) first = t }
    END { printf "first_row_s=%.1f rows_at_12s=%d p50_s=%.1f p90_s=%.1f p99_s=%.1f all_rows_s=%.1f\n", first, at12, h, n9, n99, all }' "$out/samples.txt"
  awk -v t0="$t0" 'NR > 1 { s = int($1 - t0); tx[s] += $3 - p } { p = $3 } END { printf "tx_MB_by_second:"; for (i = 0; i <= s; i++) printf " %.1f", tx[i] / 1e6; print "" }' "$out/samples.txt"
  awk -v a="$tx0" -v b="$tx1" -v c="$rx0" -v d="$rx1" 'BEGIN { printf "wire_tx_MB=%.1f wire_rx_MB=%.1f\n", (b - a) / 1e6, (d - c) / 1e6 }'
  for k in TcpActiveOpens TcpRetransSegs TcpOutSegs TcpExtTCPTimeouts TcpExtTCPSynRetrans; do
    awk -v k="$k" 'FNR == NR { if ($1 == k) a = $2; next } $1 == k { printf "%s=%d ", k, $2 - a }' "$out/nstat-before.txt" "$out/nstat-after.txt"
  done
  echo
  grep -E '^(resource_writes_scope=|metrics |phase_wall_ms )' "$out/cli.log" "$out/cli.err" | cut -d: -f2- || true
  cat "$out/time.txt"
  echo "cgroup_cpu_s=$cpu"
} | tee "$out/summary.txt"
[[ $after == "$final" ]] || { echo 'Row count changed after restart' >&2; exit 1; }
exit "$rc"
