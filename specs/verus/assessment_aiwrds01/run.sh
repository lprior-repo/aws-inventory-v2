#!/usr/bin/env bash
# Verify the real wrds01 classifier with concrete ID-specific witnesses.
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source="$here/../proofAiwRds01.rs"
out="$(timeout --kill-after=5s 240s "$VERUS_BIN" --edition=2024 --cfg inventory_verus "$source" 2>&1)" || {
    printf '%s\n' "$out"
    echo "FAIL: wrds01 proof did not verify"
    exit 1
}
count="$(grep -o 'verification results:: [0-9]* verified' <<<"$out" | grep -o '[0-9]*' || true)"
if [[ -z "$count" || "$out" != *"0 errors"* ]]; then
    printf '%s\n' "$out"
    echo "FAIL: Verus did not report verified obligations with 0 errors"
    exit 1
fi
printf 'PASS assessment_aiwrds01: %s verified, 0 errors\n' "$count"
