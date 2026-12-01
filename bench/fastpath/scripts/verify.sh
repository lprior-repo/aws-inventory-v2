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
for EP in 127.0.0.1:18080 https://127.0.0.1:18443; do
  OUT=$(mktemp -d)
  ./target/release/bench verify "$EP" "$OUT" >/dev/null
  chmod -R a+rx "$OUT"; $PSQL -f "$OUT/load.sql" >/dev/null 2>&1
  for t in listviews listresources; do for n in 1 16 100 1000; do
    a=${t}_${n}_fast; b=${t}_${n}_sdk
    d=$($PSQL -c "select count(*) from ((select * from $a except all select * from $b) union all (select * from $b except all select * from $a)) x")
    r=$($PSQL -c "select count(*) from $a")
    echo "  $EP $t items=$n rows=$r differing=$d"; [ "$d" = 0 ] || bad=1
  done; done
  XOUT=$(mktemp -d)
  ./target/sdk/sdkxml verify "$EP" "$XOUT" >/dev/null
  chmod -R a+rx "$XOUT"
  while IFS='|' read -r case rows a b; do
    echo "  $EP $case checked=$rows fast_not_in_sdk=$a sdk_not_in_fast=$b"
    [ "$a" = 0 ] && [ "$b" = 0 ] || bad=1
  done < <($PSQL -f "$XOUT/check.sql" 2>/dev/null | grep '|')
done
[ $bad = 0 ] && echo "VERIFY OK" || { echo "VERIFY FAILED"; exit 1; }
