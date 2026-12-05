#!/usr/bin/env bash
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/bench/fastpath/scripts" "$root/bench/fastpath/target/release" "$root/bench/fastpath/target/sdk"
cp "$(dirname "$0")/verify.sh" "$root/bench/fastpath/scripts/verify.sh"
cat >"$root/bench/fastpath/target/release/bench" <<'STUB'
#!/usr/bin/env bash
: >"$3/load.sql"
STUB
cat >"$root/bench/fastpath/target/sdk/sdkxml" <<'STUB'
#!/usr/bin/env bash
: >"$3/check.sql"
STUB
cat >"$root/psql" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$*" == *check.sql* ]]; then
  case "$PSQL_MODE" in
    valid) printf '%s\n' "$PSQL_ROWS" ;;
    partial) printf '%s\n' "listroles_1|4|0|0" ;;
    error) printf '%s\n' "listroles_1|4|0|0"; echo 'fixture postgres failure mid-stream' >&2; exit 19 ;;
    wrong-diff) printf '%s\n' "${PSQL_ROWS/listroles_1|4|0|0/listroles_1|4|1|0}" ;;
    duplicate) printf '%s\n' 'listroles_1|4|0|0' 'listroles_1|4|0|0' 'listroles_16|64|0|0' 'listroles_100|400|0|0' 'describeinstances_1|6|0|0' 'describeinstances_16|96|0|0' 'describeinstances_100|600|0|0' ;;
    wrong-case) printf '%s\n' "${PSQL_ROWS/listroles_1/listroles_wrong}" ;;
    wrong-count) printf '%s\n' "${PSQL_ROWS/listroles_1|4|0|0/listroles_1|0|0|0}" ;;
  esac
elif [[ " $* " == *" -c "* ]]; then
  if [[ "$*" == *"except all"* ]]; then
    printf '0\n'
  elif [[ "$PSQL_MODE" == wrong-count ]]; then
    printf '0\n'
  else
    for table in listviews_1_fast listviews_16_fast listviews_100_fast listviews_1000_fast listresources_1_fast listresources_16_fast listresources_100_fast listresources_1000_fast; do
      if [[ "$*" == *"from $table"* ]]; then
        items=${table#*_}; items=${items%_fast}; printf '%s\n' "$((items * 4))"; exit 0
      fi
    done
    printf '0\n'
  fi
fi
STUB
chmod +x "$root/bench/fastpath/target/release/bench" "$root/bench/fastpath/target/sdk/sdkxml" "$root/psql"
PSQL_ROWS=$(printf '%s\n' \
  'listroles_1|4|0|0' 'listroles_16|64|0|0' 'listroles_100|400|0|0' \
  'describeinstances_1|6|0|0' 'describeinstances_16|96|0|0' 'describeinstances_100|600|0|0')
run_case() {
  local mode=$1 want=$2 output status
  output=$(cd "$root/bench/fastpath" && PSQL="$root/psql" PSQL_MODE="$mode" PSQL_ROWS="$PSQL_ROWS" ./scripts/verify.sh 2>&1) && status=0 || status=$?
  if [[ "$want" == pass && "$status" -ne 0 ]]; then
    printf 'FAIL %s: expected success, got %s\n%s\n' "$mode" "$status" "$output" >&2
    exit 1
  fi
  if [[ "$want" == fail && "$status" -eq 0 ]]; then
    printf 'FAIL %s: expected failure, got success\n%s\n' "$mode" "$output" >&2
    exit 1
  fi
  if [[ "$mode" == error && "$output" != *'fixture postgres failure mid-stream'* ]]; then
    printf 'FAIL %s: PostgreSQL stderr was lost\n%s\n' "$mode" "$output" >&2
    exit 1
  fi
  printf 'PASS %s\n' "$mode"
}
run_case valid pass
run_case partial fail
run_case error fail
run_case wrong-diff fail
run_case duplicate fail
run_case wrong-case fail
run_case wrong-count fail
