#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
exec "$VERUS_BIN" --edition 2024 --crate-type lib --cfg inventory_verus --no-cheating --num-threads 8 "$here/proofSharedVerusVisibility.rs"
