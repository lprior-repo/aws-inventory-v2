#!/usr/bin/env bash
set -euo pipefail
: "${FLUX_BIN:?Point FLUX_BIN at the pinned Flux executable}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
source="$root/specs/flux/proofAib24.rs"
out="$(timeout --kill-after=5s 90s "$FLUX_BIN" --edition=2024 --crate-type=lib --crate-name=inventory_assessment_aib24 "$source" 2>&1)" || {
    printf '%s\n' "$out"
    echo "FAIL: Flux proof did not check"
    exit 1
}
if ! grep -Eq 'summary\. 5 functions processed: 5 checked; 0 trusted; 0 ignored\. [0-9]+ constraints solved\.' <<<"$out"; then
    printf '%s\n' "$out"
    echo "FAIL: Flux did not check all AIB24 proof functions"
    exit 1
fi
printf '%s\n' "$out"
