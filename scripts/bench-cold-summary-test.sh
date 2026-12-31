#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
summary="$ROOT/scripts/bench-cold-summary.awk"
check() {
  local final=$1 samples=$2 expected=$3 actual
  actual=$(printf '%s' "$samples" | awk -v t0=100 -v final="$final" -f "$summary")
  if [[ $actual != "$expected" ]]; then
    printf 'Expected: %s\nActual:   %s\n' "$expected" "$actual" >&2
    return 1
  fi
}
check 0 $'100.2 0 0\n102 0 0\n' 'first_row_s=NA rows_at_12s=0 p50_s=NA p90_s=NA p99_s=NA all_rows_s=NA'
check 100 $'113 100 0\n' 'first_row_s=13.0 rows_at_12s=NA p50_s=13.0 p90_s=13.0 p99_s=13.0 all_rows_s=13.0'
check 10 $'100 10 0\n101 10 0\n' 'first_row_s=0.0 rows_at_12s=10 p50_s=0.0 p90_s=0.0 p99_s=0.0 all_rows_s=0.0'
check 10 $'101 5 0\n102 9 0\n103 10 0\n' 'first_row_s=1.0 rows_at_12s=10 p50_s=1.0 p90_s=2.0 p99_s=3.0 all_rows_s=3.0'
check 10 '' 'first_row_s=NA rows_at_12s=NA p50_s=NA p90_s=NA p99_s=NA all_rows_s=NA'
printf '5 benchmark summary regression cases passed\n'
