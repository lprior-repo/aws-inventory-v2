#!/usr/bin/env bash
set -euo pipefail
: "${INVENTORY_POSTGRES_URL:?set INVENTORY_POSTGRES_URL to a disposable PostgreSQL database}"
cargo test --locked -p inventory-control --test contracts --test client
cargo test --locked -p inventory-control --test postgres -- --ignored --test-threads=1
cargo test --locked --features fleet --test fleet_e2e warm_daemon -- --ignored --test-threads=1
