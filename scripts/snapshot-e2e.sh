#!/usr/bin/env bash
# End-to-end check of `aws-inventory snapshot` with the real binary against a
# disposable database on any PostgreSQL server (16 or later) loaded with the
# cmdb-ui operations fixture (fixture.sql + topology.sql).
#
# Usage: PGHOST=... PGPORT=... PGUSER=... scripts/snapshot-e2e.sh [BINARY]
# Needs psql, flock, python3 and the generated catalog/aws-api.catalog.
set -euo pipefail
umask 077

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
bin=${1:-$root/target/debug/aws-inventory}
catalog=$root/catalog/aws-api.catalog
fixture=$root/crates/cmdb-ui/tests/operations
database=snapshot_e2e_$$
work=$(mktemp -d)
history=$work/history
mkdir "$history"

cleanup() {
    psql -q -d postgres -c "DROP DATABASE IF EXISTS $database" >/dev/null 2>&1 || true
    rm -rf -- "$work"
}
trap cleanup EXIT

fail() {
    printf 'snapshot e2e: %s\n' "$*" >&2
    exit 1
}

psql -q -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE $database"
psql -q -d "$database" -v ON_ERROR_STOP=1 -v items=1201 -v dense_map=off -f "$fixture/fixture.sql" >/dev/null
psql -q -d "$database" -v ON_ERROR_STOP=1 -f "$fixture/topology.sql" >/dev/null
# fixture.sql predates the tag observation columns the reader now selects
# (crates/engine/src/inventory/postgres/schema/shared.rs), and stores a
# minimal reviewed catalog that RuntimeCatalog rejects: use the real one.
python3 -c 'import sys; print("\\\\x" + open(sys.argv[1], "rb").read().hex())' "$catalog" >"$work/catalog.hex"
psql -q -d "$database" -v ON_ERROR_STOP=1 >/dev/null <<SQL
ALTER TABLE inventory.tag_observations
  ADD COLUMN dedicated_scope bytea, ADD COLUMN observation_scope bytea,
  ADD COLUMN observation_sweep text NOT NULL DEFAULT '', ADD COLUMN inline_sweep text NOT NULL DEFAULT '',
  ADD COLUMN selected_source text NOT NULL DEFAULT '' CHECK(selected_source IN('','inline','dedicated')),
  ADD COLUMN selected_observed_at bigint, ADD COLUMN selected_sweep text NOT NULL DEFAULT '',
  ADD COLUMN payload_source text NOT NULL DEFAULT '' CHECK(payload_source IN('','inline','dedicated')),
  ADD COLUMN payload_sweep text NOT NULL DEFAULT '',
  ADD COLUMN dedicated_observed_at bigint CHECK(dedicated_observed_at>=0),
  ADD COLUMN dedicated_last_complete_at bigint CHECK(dedicated_last_complete_at>=0);
CREATE TEMP TABLE reviewed(value bytea);
\copy reviewed FROM '$work/catalog.hex'
UPDATE inventory.metadata SET value=(SELECT value FROM reviewed) WHERE key='reviewed_catalog';
UPDATE inventory.metadata SET value=sha256((SELECT value FROM reviewed)) WHERE key='catalog_digest';
SQL

export SNAPSHOT_E2E_URL="postgres://${PGUSER:-postgres}@${PGHOST:-localhost}:${PGPORT:-5432}/$database"
case ${PGHOST:-} in /*) export SNAPSHOT_E2E_URL="postgres://${PGUSER:-postgres}@localhost:${PGPORT:-5432}/$database?host=$PGHOST" ;; esac

run() {
    local status=0
    output=$("$bin" snapshot --database-env SNAPSHOT_E2E_URL --catalog "$1" --history-dir "$history") || status=$?
    printf '%s (exit %s)\n' "$output" "$status"
    code=$status
}

run "$catalog"
[[ $code == 0 && $output == published\ *.snap ]] || fail "first run: $output"
first=${output#published }
[[ $(ls "$history") == "$first" ]] || fail "history does not hold exactly $first"

run "$catalog"
[[ $code == 0 && $output == unchanged ]] || fail "second run: $output"

printf 'not a catalog' >"$work/other.catalog"
run "$work/other.catalog"
[[ $code == 1 && -z $output ]] || fail "unreadable catalog file: $output"

psql -q -d "$database" -v ON_ERROR_STOP=1 \
    -c "UPDATE inventory.metadata SET key='saved_catalog' WHERE key='reviewed_catalog'" \
    -c "INSERT INTO inventory.metadata SELECT 'reviewed_catalog', convert_to('other','UTF8')" \
    -c "UPDATE inventory.metadata SET value=sha256(convert_to('other','UTF8')) WHERE key='catalog_digest'"
run "$catalog"
[[ $code == 3 && $output == "refused catalog" ]] || fail "catalog mismatch: $output"
psql -q -d "$database" -v ON_ERROR_STOP=1 \
    -c "DELETE FROM inventory.metadata WHERE key='reviewed_catalog'" \
    -c "UPDATE inventory.metadata SET key='reviewed_catalog' WHERE key='saved_catalog'" \
    -c "UPDATE inventory.metadata SET value=sha256((SELECT value FROM inventory.metadata WHERE key='reviewed_catalog')) WHERE key='catalog_digest'"
[[ $(ls "$history") == "$first" ]] || fail "a refusal changed the history directory"

status=0
output=$(flock "$history" "$bin" snapshot --database-env SNAPSHOT_E2E_URL --catalog "$catalog" --history-dir "$history") || status=$?
printf '%s (exit %s, directory locked by another process)\n' "$output" "$status"
[[ $status == 4 && $output == busy ]] || fail "locked directory: $output"

ln -s "$history/$first" "$history/link.snap"
run "$catalog"
[[ $code == 3 && $output == "refused history_invalid" ]] || fail "symlink in history: $output"
rm "$history/link.snap"
[[ $(ls "$history") == "$first" ]] || fail "a refusal changed the history directory"

as_of=$(( 10#${first%%-*} + 1 ))
rows=$("$bin" sql --local-history --history-dir "$history" --history-catalog "$catalog" \
    --as-of-local-ms "$as_of" \
    "SELECT id, kind_state, confidence FROM resources ORDER BY id LIMIT 3")
printf '%s\n' "$rows"
grep -q "coverage=" <<<"$rows" || fail "query output has no coverage line"
grep -q 'i-000001' <<<"$rows" || fail "query output lacks the first instance"
grep -Eq '\| (verified|partial|unknown) ' <<<"$rows" || fail "query output lacks confidence values"

psql -q -d "$database" -v ON_ERROR_STOP=1 -c "DELETE FROM inventory.resources WHERE id='i-000001'" -c "DELETE FROM inventory.kind_0 WHERE id='i-000001'"
run "$catalog"
[[ $code == 0 && $output == published\ *.snap ]] || fail "run after a change: $output"
[[ $(ls "$history" | wc -l) == 2 ]] || fail "history should hold two files"
before=$("$bin" sql --local-history --history-dir "$history" --history-catalog "$catalog" \
    --as-of-local-ms "$as_of" "SELECT id FROM resources ORDER BY id LIMIT 3")
grep -q 'i-000001' <<<"$before" || fail "as-of query lost the deleted instance"
after=$("$bin" sql --local-history --history-dir "$history" --history-catalog "$catalog" \
    --as-of-local-ms 9000000000000 "SELECT id FROM resources ORDER BY id LIMIT 3")
grep -q 'i-000001' <<<"$after" && fail "latest file still holds the deleted instance"
printf 'snapshot e2e: ok\n'
