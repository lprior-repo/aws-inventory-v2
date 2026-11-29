#!/usr/bin/env bash
set -euo pipefail

: "${INVENTORY_POSTGRES_URL:?set a disposable PostgreSQL 18+ administrative fixture URL with CREATEDB}"

cargo test --locked -p inventory-control --test contracts --test client
cargo test --locked -p inventory-control --test postgres -- --ignored --test-threads=1
cargo test --locked -p inventory-writer --lib
cargo test --locked -p inventory-writer --test postgres_writer -- --ignored --test-threads=1
cargo test --locked -p inventory-engine --test inventory_store commit_concurrency -- --ignored --test-threads=1
cargo test --locked -p inventory-engine --lib limiter::retained
cargo test --locked -p inventory-sweep --lib execution::quota::tests
cargo test --locked -p inventory-read --lib
cargo test --locked -p inventory-read --test native_read -- --ignored --test-threads=1
cargo test --locked -p aws-wire --test transport
cargo test --locked -p inventory-fleet-core --test budgets
cargo test --locked --features fleet --bin aws-inventory fleet_command
cargo test --locked --features fleet --test fleet_e2e fleet_contract_ -- --ignored --test-threads=1
cargo test --locked --features fleet --test fleet_e2e warm_daemon -- --ignored --test-threads=1
cargo test --locked --features fleet --test fleet_e2e native_reader_cli -- --ignored --test-threads=1
