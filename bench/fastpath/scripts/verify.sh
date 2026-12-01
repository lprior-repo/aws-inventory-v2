#!/usr/bin/env bash
# Run both clients through every fixture chain and diff the rows in PostgreSQL.
set -euo pipefail
ADDR=${ADDR:-127.0.0.1:18080}
OUT=${OUT:-/tmp/verify}
PSQL=${PSQL:-psql -h /tmp/pgsock -p 55432 -U postgres -qAt -v ON_ERROR_STOP=1}
./target/release/bench verify "$ADDR" "$OUT" | sed 's/^/  /'
chmod -R a+r "$OUT"
$PSQL -f "$OUT/load.sql" >/dev/null 2>&1
bad=0
for t in listviews listresources; do for n in 1 16 100 1000; do
  a=${t}_${n}_fast; b=${t}_${n}_sdk
  d=$($PSQL -c "select count(*) from ((select * from $a except all select * from $b) union all (select * from $b except all select * from $a)) x")
  r=$($PSQL -c "select count(*) from $a")
  echo "  postgres $t items=$n rows=$r differing=$d"; [ "$d" = 0 ] || bad=1
done; done
[ $bad = 0 ] && echo "VERIFY OK" || { echo "VERIFY FAILED"; exit 1; }
