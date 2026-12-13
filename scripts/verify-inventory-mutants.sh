#!/usr/bin/env bash
# Run inside scripts/verify-inventory-performance.sh's disposable fixture.
set -euo pipefail
cd "$(dirname "$0")/.."
export PROPTEST_CASES=1024
out=${MUTATION_RESULTS:-$(mktemp -d "${TMPDIR:-/tmp}/inventory-mutations.XXXXXXXX")}
echo "Mutation logs in $out"
run_suite() {
    local name=$1 minimum=$2
    shift 2
    mkdir -p "$out/$name"
    cargo mutants --list "$@" > "$out/$name/selection.txt"
    if (( $(wc -l < "$out/$name/selection.txt") < minimum )); then
        echo "Mutation selection shrank below $minimum in $name. Check file and function filters." >&2
        exit 1
    fi
    cargo mutants -j 1 -o "$out/$name" "$@"
}
if [[ ${1:-all} != engine ]]; then
    run_suite transport 7 -p inventory-sdk-runtime -f crates/sdk-runtime/src/transport/idle.rs -f crates/sdk-runtime/src/transport/socket.rs \
        -F 'replace PoolGeneration::retire with|replace is_admission_timeout -> bool with false|replace ensure_pool_current ->|replace == with != in IdleRegistry::finish_request|replace link_idle_origin with' \
        -C --lib -- transport
fi
if [[ ${1:-all} != transport ]]; then
    : "${INVENTORY_POSTGRES_URL:?Missing PostgreSQL fixture}"
    # A broken schema can leave other tests waiting for PostgreSQL locks after
    # the first assertion fails. Allow the suite to report those failures.
    export CARGO_MUTANTS_MINIMUM_TEST_TIMEOUT="${CARGO_MUTANTS_MINIMUM_TEST_TIMEOUT:-180}"
    run_suite engine 9 -p inventory-engine \
        -f crates/engine/src/inventory/postgres/commit.rs \
        -f crates/engine/src/inventory/postgres/commit/locking.rs \
        -f crates/engine/src/inventory/postgres/schema.rs \
        -F 'delete ! in read_state_connection|replace == with != in initialize$|replace publish ->|replace == with != in initialize_shared|replace groupable_page_batch -> bool with false|delete ! in Plan::acquire_groups|replace > with < in Plan::concurrent|replace persist_empty_terminal_pages .* with Ok\(None\)' \
        -C --test=it -- -- --ignored --test-threads=2 given_interrupted_batch given_concurrent_creators postgres_page::locking:: postgres_page::grouped_persistence::
fi
