#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

out="$(timeout --kill-after=5s 240s "$VERUS_BIN" --edition=2024 --crate-type=lib --cfg inventory_verus "$root/proofID.rs" 2>&1)" || {
    printf '%s\n' "$out"
    echo "FAIL: Verus proof dispatcher did not verify"
    exit 1
}
count="$(grep -o 'verification results:: [0-9]* verified' <<<"$out" | grep -o '[0-9]*' || true)"
if [[ -z "$count" || "$out" != *"0 errors"* ]]; then
    printf '%s\n' "$out"
    echo "FAIL: Verus did not report verified obligations with 0 errors"
    exit 1
fi
printf 'PASS AIB24 dispatcher proofs: %s verified, 0 errors\n' "$count"

: "${FLUX_BIN:?Point at the pinned Flux executable}"
flux_out="$(timeout --kill-after=5s 90s "$FLUX_BIN" --edition=2024 --crate-type=lib --crate-name inventory_assessment_aib24 "$root/proofID.rs" 2>&1)" || {
    printf '%s\n' "$flux_out"
    echo "FAIL: Flux proof dispatcher did not check"
    exit 1
}
if ! grep -Eq 'summary\..*[1-9][0-9]* checked; 0 trusted; 0 ignored\.' <<<"$flux_out"; then
    printf '%s\n' "$flux_out"
    echo "FAIL: Flux did not report a positive checked count with zero trusted and ignored functions"
    exit 1
fi
printf '%s\n' "$flux_out"
