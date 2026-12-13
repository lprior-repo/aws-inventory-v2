#!/usr/bin/env bash
# No AWS account, credentials or profiler required. Run in a clean checkout
# with the catalog bootstrapped and PostgreSQL 18 binaries on PATH.
set -euo pipefail
cd "$(dirname "$0")/.."
export PROPTEST_CASES=1024
export INVENTORY_TEST_PG_STAT_STATEMENTS=1

# Run these lanes separately from correctness checks. Prepare both binaries
# from release builds with matching dependencies, features and catalog inputs.
# The provenance check includes the whole Cargo.lock digest. Rebuild both
# sources with one compatible lockfile or treat the samples as incomparable.
# --paired BASELINE_CMDB_BENCH NEW_RESULT_DIRECTORY
# --emulator RELEASE_COLLECTOR RESULT_FILE
case ${1:-} in
    --paired)
        [[ $# == 3 && -x $2 && ! -e $3 ]] || { echo "Expected a baseline executable and a new result directory" >&2; exit 2; }
        mkdir -p "$3"
        bench=(cargo run --release --locked -p cmdb-bench --no-default-features --)
        inputs=(suite run --profile smoke --family cpu,network --seed 20261213 --workers 2 --warmup 2 --samples 7)
        "$2" "${inputs[@]}" --out "$3/baseline"
        "${bench[@]}" "${inputs[@]}" --out "$3/candidate"
        # Comparison rejects incomplete coverage or incompatible provenance.
        exec "${bench[@]}" suite compare --baseline "$3/baseline/report.json" \
            --candidate "$3/candidate/report.json" --min-samples 7 --out "$3/comparison"
        ;;
    --emulator)
        : "${INVENTORY_POSTGRES_URL:?Set a disposable PostgreSQL fixture URL for the emulator}"
        [[ $# == 3 && -x $2 && ! -e $3 ]] || { echo "Expected a release collector and a new result file" >&2; exit 2; }
        exec cargo run --release --locked -p cmdb-bench --no-default-features --features collector -- \
            sweep --collector "$2" --profile full --build release --runs 3 \
            --proxy rps=3000,latency_ms=0 --gate performance --out "$3"
        ;;
esac

if [[ ${1:-} == --fixture ]]; then
    : "${INVENTORY_POSTGRES_URL:?Missing disposable PostgreSQL fixture}"
    cargo test --locked -p inventory-sdk-runtime
    cargo test --locked -p inventory-engine -p inventory-writer
    cargo test --locked -p inventory-engine --test it -- --ignored --test-threads=1 --nocapture \
        postgres_interrupted_init:: postgres_page:: postgres_work:: postgres_schema_upgrade:: postgres_references::
    cargo test --locked -p inventory-writer --test postgres_writer -- --ignored --test-threads=1
    scripts/verify-inventory-mutants.sh
    exit 0
fi

rustfmt --check --edition 2024 --config skip_children=true \
    crates/sdk-runtime/src/transport{,_tests}.rs crates/sdk-runtime/src/transport/*.rs crates/sdk-runtime/src/transport_tests/*.rs \
    crates/engine/src/inventory/postgres/{schema,schema/extensions,schema/kinds,references,references/guard,commit}.rs \
    crates/engine/src/inventory/postgres/commit/{grouped,batching,facet_write,locking,locking/discovery,queue,queue/terminal,resource_write,resources,resources/retained}.rs \
    crates/engine/tests/{postgres_page,postgres_page/grouped_persistence,postgres_page/locking,postgres_interrupted_init,postgres_schema_upgrade,postgres_work/success,retained_quota}.rs \
    crates/harness/src/postgres/fixture.rs \
    crates/cmdb-bench/src/{main,sweep,sweep/args,sweep/gate,sweep/proxy,sweep/proxy/series}.rs

packages=(-p inventory-sdk-runtime -p inventory-engine -p inventory-writer)
cargo clippy --locked "${packages[@]}" --lib --no-deps -- -D warnings
cargo test --locked -p cmdb-bench --no-default-features sweep::
cargo run --locked -p cmdb-bench --no-default-features -- suite postgres-fixture -- \
    "$PWD/scripts/verify-inventory-performance.sh" --fixture
if [[ ${1:-} == --focused ]]; then
    exec scripts/verify-tla.sh --bounded
fi
scripts/verify-tla.sh
cargo test --locked -p inventory-sweep
cargo test --locked -p cmdb-bench --no-default-features --features collector sweep::
