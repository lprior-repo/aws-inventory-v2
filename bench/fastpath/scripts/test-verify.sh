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
    partial) printf '%s\n' "roles_1|1|0|0" ;;
    error) printf '%s\n' "roles_1|1|0|0"; echo 'fixture postgres failure mid-stream' >&2; exit 19 ;;
    wrong-diff) printf '%s\n' "${PSQL_ROWS/roles_1|1|0|0/roles_1|1|1|0}" ;;
    duplicate) printf '%s\n' 'roles_1|1|0|0' 'roles_1|1|0|0' 'roles_16|1|0|0' 'roles_100|1|0|0' 'instances_1|1|0|0' 'instances_16|1|0|0' 'instances_100|1|0|0' ;;
    wrong-case) printf '%s\n' "${PSQL_ROWS/roles_1/roles_wrong}" ;;
  esac
elif [[ " $* " == *" -c "* ]]; then
  printf '0\n'
fi
STUB
chmod +x "$root/bench/fastpath/target/release/bench" "$root/bench/fastpath/target/sdk/sdkxml" "$root/psql"
PSQL_ROWS=$(printf '%s\n' \
  'roles_1|1|0|0' 'roles_16|1|0|0' 'roles_100|1|0|0' \
  'instances_1|1|0|0' 'instances_16|1|0|0' 'instances_100|1|0|0')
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
