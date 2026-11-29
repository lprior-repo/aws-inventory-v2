#!/usr/bin/env bash
set -euo pipefail

if [ -z "${INVENTORY_POSTGRES_URL:-}" ]; then
  printf '%s\n' 'Set INVENTORY_POSTGRES_URL to a PostgreSQL administrative fixture URL (CREATEDB privilege required).' >&2
  exit 2
fi

cargo test --locked -p inventory-fleet-core -p inventory-fleet
cargo test --locked --features fleet --bin aws-inventory fleet_command
cargo test --locked --features fleet --test fleet_e2e -- --ignored --skip fleet_throughput_probe --test-threads=1
