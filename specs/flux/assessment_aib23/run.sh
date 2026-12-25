#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"
source="$root/specs/flux/proofAib23.rs"
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT

flux_bin="${FLUX_BIN:-flux}"
run_flux() {
    local name="$1"
    shift
    timeout --kill-after=5s 180s "$flux_bin" --cfg flux --edition 2024 --crate-type lib \
        --emit metadata -o "$temp/$name.rmeta" "$@" "$source" >"$temp/$name.log" 2>&1
}

run_flux positive
if ! grep -Fq 'summary.' "$temp/positive.log" || grep -Eq 'error\[E[0-9]+\]' "$temp/positive.log"; then
    cat "$temp/positive.log"
    echo 'FAIL: Flux positive proof did not produce a clean summary'
    exit 1
fi

if run_flux expected_violation --cfg flux_expect_violation; then
    cat "$temp/expected_violation.log"
    echo 'FAIL: Flux accepted the invalid-model refinement witness'
    exit 1
fi
if ! grep -Fq 'error[E0999]: refinement type error' "$temp/expected_violation.log" \
    || ! grep -Fq 'invalid_model_refinement_is_rejected' "$temp/expected_violation.log"; then
    cat "$temp/expected_violation.log"
    echo 'FAIL: Flux rejected the invalid-model witness for an unexpected reason'
    exit 1
fi
printf 'PASS assessment_aib23_flux: positive refinements checked; invalid-model witness rejected\n'
