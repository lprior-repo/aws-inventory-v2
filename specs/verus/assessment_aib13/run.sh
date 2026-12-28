#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the pinned verus binary}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source="$here/../proofAssessmentAib13.rs"
verify() {
    timeout --kill-after=5s 240s "$VERUS_BIN" --edition=2024 --cfg inventory_verus "$@" "$source"
}
summary() {
    grep -E '^verification results:: [0-9]+ verified, [0-9]+ errors$' <<<"$1" || true
}
if ! out="$(verify 2>&1)"; then
    printf '%s\n' "$out"
    echo "FAIL: AIB13 Verus proof did not verify"
    exit 1
fi
receipt="$(summary "$out")"
if [[ ! "$receipt" =~ ^verification\ results::\ ([1-9][0-9]*)\ verified,\ 0\ errors$ ]]; then
    printf '%s\n' "$out"
    echo "FAIL: expected one positive, nonzero verification receipt"
    exit 1
fi
count="${BASH_REMATCH[1]}"
if negative="$(verify --cfg aib13_negative_control 2>&1)"; then
    printf '%s\n' "$negative"
    echo "FAIL: AIB13 rejected-total control unexpectedly verified"
    exit 1
else
    rc=$?
fi
negative_receipt="$(summary "$negative")"
if [[ "$rc" -ne 1 || ! "$negative_receipt" =~ ^verification\ results::\ [1-9][0-9]*\ verified,\ 1\ errors$ ]] ||
   ! grep -Fq 'assertion failed' <<<"$negative" ||
   ! grep -Fq 'assert(decision::checked_add_matches_spec(2, 3, 6));' <<<"$negative"; then
    printf '%s\n' "$negative"
    echo "FAIL: AIB13 negative control did not fail at its financial assertion"
    exit 1
fi
printf 'PASS assessment_aib13: %s verified, 0 errors; rejected-total proof control failed as expected\n' "$count"
