#!/usr/bin/env bash
# Correctness: every fixture chain through the generated path and the official
# SDK, over HTTP and HTTPS; rows compared in PostgreSQL.
#   JSON (Resource Explorer): full rows, EXCEPT ALL both directions.
#   XML (IAM, EC2): every scalar and nested path the SDK exposes, projected
#   from the generated jsonb with SQL, EXCEPT ALL against the SDK's values.
set -euo pipefail
cd "$(dirname "$0")/.."
PSQL=${PSQL:-psql -h /tmp/pgsock -p 55432 -U postgres -qAt -v ON_ERROR_STOP=1}
bad=0
expected_cases=(listroles_1 listroles_16 listroles_100 describeinstances_1 describeinstances_16 describeinstances_100)
expected_json_rows() { echo $(( $1 * 4 )); }
expected_xml_rows() {
  local case_name=$1 items=${1##*_} total
  total=$((items * 4))
  case "$case_name" in
    listroles_*) echo "$total" ;;
    describeinstances_*) echo $(( total + total / 2 )) ;;
    *) return 1 ;;
  esac
}
for EP in 127.0.0.1:18080 https://127.0.0.1:18443; do
  OUT=$(mktemp -d)
  ./target/release/bench verify "$EP" "$OUT" >/dev/null
  chmod -R a+rx "$OUT"; $PSQL -f "$OUT/load.sql" >/dev/null 2>&1
  for t in listviews listresources; do for n in 1 16 100 1000; do
    a=${t}_${n}_fast; b=${t}_${n}_sdk
    d=$($PSQL -c "select count(*) from ((select * from $a except all select * from $b) union all (select * from $b except all select * from $a)) x")
    r=$($PSQL -c "select count(*) from $a")
    expected=$(expected_json_rows "$n")
    echo "  $EP $t items=$n rows=$r expected=$expected differing=$d"
    [ "$d" = 0 ] && [ "$r" = "$expected" ] || bad=1
  done; done
  XOUT=$(mktemp -d)
  ./target/sdk/sdkxml verify "$EP" "$XOUT" >/dev/null
  chmod -R a+rx "$XOUT"
  if $PSQL -f "$XOUT/check.sql" >"$XOUT/check.stdout" 2>"$XOUT/check.stderr"; then
    cat "$XOUT/check.stderr" >&2
  else
    cat "$XOUT/check.stderr" >&2
    exit 1
  fi
  declare -A seen_cases=()
  case_count=0
  while IFS='|' read -r c rows a b extra; do
    [ -n "$c" ] || continue
    case_count=$((case_count + 1))
    expected=$(expected_xml_rows "$c")
    echo "  $EP $c checked=$rows expected=$expected fast_not_in_sdk=$a sdk_not_in_fast=$b"
    if [[ ! " ${expected_cases[*]} " == *" $c "* ]] || [[ -n "${seen_cases[$c]+present}" ]] || [ -n "$extra" ]; then
      bad=1
    else
      seen_cases[$c]=1
    fi
    [[ "$rows" =~ ^[0-9]+$ && "$a" =~ ^[0-9]+$ && "$b" =~ ^[0-9]+$ ]] || bad=1
    [ "$rows" = "$expected" ] || bad=1
    [ "$a" = 0 ] && [ "$b" = 0 ] || bad=1
  done < "$XOUT/check.stdout"
  [ "$case_count" = "${#expected_cases[@]}" ] || bad=1
  for c in "${expected_cases[@]}"; do
    [ -n "${seen_cases[$c]+present}" ] || bad=1
  done
done
[ "$bad" = 0 ] && echo "VERIFY OK" || { echo "VERIFY FAILED"; exit 1; }
