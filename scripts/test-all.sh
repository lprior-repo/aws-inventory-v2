#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd -- "$repo_root"

cargo run --locked -p inventory-harness --bin inventory-harness -- \
    postgres fixture -- cargo test --locked --workspace
scripts/test-sdk-parity.sh
