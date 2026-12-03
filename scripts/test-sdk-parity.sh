#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -z "${SDK_PARITY_CATALOG:-}" ]]; then
    (
        cd -- "$repo_root"
        cargo run --locked --release -p inventory-harness --bin inventory-harness -- \
            catalog bootstrap --root .
    )
    SDK_PARITY_CATALOG="$repo_root/catalog/aws-api.catalog"
fi
export SDK_PARITY_CATALOG
[[ "$SDK_PARITY_CATALOG" == /* && -f "$SDK_PARITY_CATALOG" ]] || {
    printf 'SDK_PARITY_CATALOG must name an existing absolute catalog path\n' >&2
    exit 2
}
exec cargo test --locked --manifest-path "$repo_root/tests/sdk-parity/Cargo.toml" "$@"
