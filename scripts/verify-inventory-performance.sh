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
# --paired-db BASELINE_CMDB_BENCH NEW_RESULT_DIRECTORY [SCENARIO_FILTER] (requires jq)
# --emulator RELEASE_COLLECTOR RESULT_FILE
case ${1:-} in
    --paired-db)
        [[ -n ${INVENTORY_POSTGRES_URL:+set} ]] || { echo "Set INVENTORY_POSTGRES_URL to a disposable PostgreSQL fixture URL" >&2; exit 2; }
        command -v jq >/dev/null || { echo "--paired-db requires jq to read Cargo's JSON build output" >&2; exit 2; }
        [[ ( $# == 3 || $# == 4 ) && -x $2 && ! -e $3 ]] || { echo "Expected a baseline executable, a new result directory and an optional scenario filter" >&2; exit 2; }
        mkdir -p "$3"
        # The baseline may itself be in Cargo's release target directory.
        cp -- "$2" "$3/baseline-bin"
        # Build before either measured round. No build overlaps the samples.
        cargo build --release --locked -p cmdb-bench --no-default-features \
            --message-format=json-render-diagnostics > "$3/build.jsonl"
        candidate=$(jq -ern '
            [inputs | select(.reason == "compiler-artifact" and
                             .target.name == "cmdb-bench" and .executable != null)
                    | .executable]
            | if length == 1 and
                 (.[0] | type == "string" and length > 0 and (test("[\\x00\\r\\n]") | not))
              then .[0]
              else error("Expected exactly one cmdb-bench executable from Cargo")
              end
        ' < "$3/build.jsonl")
        cp -- "$candidate" "$3/candidate-bin"
        sha256sum "$3/baseline-bin" "$3/candidate-bin" > "$3/binaries.sha256"
        bench=("$3/candidate-bin")
        baseline="$3/baseline-bin"
        "$baseline" suite list --profile standard --family all --out "$3/baseline-catalogue" > /dev/null
        inputs=(suite run --profile standard --family database --filter "${4:-batch32-pool8-one-sweep}" --seed 20261213 --workers 1 --warmup 1 --samples 3)
        {
            date -u '+%Y-%m-%dT%H:%M:%SZ'
            uname -a
            if command -v lscpu >/dev/null; then lscpu; fi
            if command -v free >/dev/null; then free -b; fi
            if command -v lsblk >/dev/null; then lsblk -b -o NAME,TYPE,SIZE,ROTA,MODEL,MOUNTPOINTS; fi
            for file in /sys/fs/cgroup/cpu.max /sys/fs/cgroup/memory.max; do
                if [[ -r $file ]]; then printf '%s ' "$file"; cat "$file"; fi
            done
        } > "$3/host.txt"
        # The connection URL is deliberately omitted from the evidence.
        "${bench[@]}" suite postgres-settings > "$3/postgres-settings.tsv"
        data_directory=$(awk -F '\t' '$1 == "data_directory" {print $2}' "$3/postgres-settings.tsv")
        if [[ -d $data_directory && -e $data_directory/PG_VERSION ]]; then
            {
                printf 'Matching data path on benchmark host %s\n' "$data_directory"
                printf 'Matching WAL path on benchmark host %s\n' "$(readlink -f -- "$data_directory/pg_wal")"
                printf '%s\n' 'Confirm that this path belongs to the connected PostgreSQL server.'
                if command -v findmnt >/dev/null; then
                    findmnt -o SOURCE,TARGET,FSTYPE -T "$data_directory" || true
                    findmnt -o SOURCE,TARGET,FSTYPE -T "$data_directory/pg_wal" || true
                fi
            } >> "$3/host.txt"
        else
            printf '%s\n' 'Database storage is not visible on the benchmark host.' >> "$3/host.txt"
        fi
        "$baseline" "${inputs[@]}" --out "$3/baseline-first"
        "${bench[@]}" "${inputs[@]}" --out "$3/candidate-second"
        "${bench[@]}" "${inputs[@]}" --out "$3/candidate-first"
        "$baseline" "${inputs[@]}" --out "$3/baseline-second"
        first_status=0
        "${bench[@]}" suite compare --baseline "$3/baseline-first/report.json" \
            --candidate "$3/candidate-second/report.json" --baseline-manifest "$3/baseline-catalogue/manifest.json" \
            --min-samples 3 --out "$3/compare-first" || first_status=$?
        second_status=0
        "${bench[@]}" suite compare --baseline "$3/baseline-second/report.json" \
            --candidate "$3/candidate-first/report.json" --baseline-manifest "$3/baseline-catalogue/manifest.json" \
            --min-samples 3 --out "$3/compare-second" || second_status=$?
        if ((first_status != 0 || second_status != 0)); then
            printf 'Comparison exit codes: %s, %s\n' "$first_status" "$second_status" >&2
            exit 1
        fi
        exit 0
        ;;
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
        [[ -n ${INVENTORY_POSTGRES_URL:+set} ]] || { echo "Set INVENTORY_POSTGRES_URL to a disposable PostgreSQL fixture URL for the emulator" >&2; exit 2; }
        [[ $# == 3 && -x $2 && ! -e $3 ]] || { echo "Expected a release collector and a new result file" >&2; exit 2; }
        exec cargo run --release --locked -p cmdb-bench --no-default-features --features collector -- \
            sweep --collector "$2" --profile full --build release --runs 3 \
            --proxy rps=3000,latency_ms=0 --gate performance --out "$3"
        ;;
esac

if [[ ${1:-} == --fixture ]]; then
    [[ -n ${INVENTORY_POSTGRES_URL:+set} ]] || { echo "Missing disposable PostgreSQL fixture in INVENTORY_POSTGRES_URL" >&2; exit 2; }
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
