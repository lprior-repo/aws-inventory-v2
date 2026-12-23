#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

require_verus_contract() {
    local function_name="$1"
    local contract="$2"
    awk -v function_name="$function_name" -v contract="$contract" '
        /^$/ { verified = 0; specified = 0 }
        /verus_verify/ { verified = 1 }
        index($0, contract) { specified = 1 }
        index($0, "fn " function_name "(") {
            if (verified && specified) found = 1
            verified = 0
            specified = 0
        }
        END { exit !found }
    ' "$root/proofID.rs" || {
        printf 'FAIL: missing Verus contract for %s\n' "$function_name"
        exit 1
    }
}

require_flux_contract() {
    local function_name="$1"
    local signature="$2"
    awk -v function_name="$function_name" -v signature="$signature" '
        /^$/ { specified = 0 }
        index($0, signature) { specified = 1 }
        index($0, "fn " function_name "(") {
            if (specified) found = 1
            specified = 0
        }
        END { exit !found }
    ' "$root/proofID.rs" || {
        printf 'FAIL: missing Flux contract for %s\n' "$function_name"
        exit 1
    }
}

require_verus_contract verify_aib24_ec2_gpu_classification 'ensures result == aib24_decision::ProductClass::Ec2Gpu'
require_verus_contract verify_aib24_sagemaker_gpu_classification 'ensures result == aib24_decision::ProductClass::SageMakerGpu'
require_verus_contract verify_aib24_wrong_product_is_unclassified 'ensures result == aib24_decision::ProductClass::Unclassified'
require_verus_contract verify_aib24_unknown_service_is_unclassified 'ensures result == aib24_decision::ProductClass::Unclassified'
require_verus_contract verify_aib24_service_code_boundary 'ensures result == (service_code == 1 || service_code == 2)'
require_flux_contract verify_aib24_ec2_gpu_classification 'flux::sig(fn() -> aib24_decision::ProductClass[1])'
require_flux_contract verify_aib24_sagemaker_gpu_classification 'flux::sig(fn() -> aib24_decision::ProductClass[2])'
require_flux_contract verify_aib24_wrong_product_is_unclassified 'flux::sig(fn() -> aib24_decision::ProductClass[0])'
require_flux_contract verify_aib24_unknown_service_is_unclassified 'flux::sig(fn() -> aib24_decision::ProductClass[0])'
require_flux_contract verify_aib24_service_code_boundary 'flux::sig(fn(service_code: u8) -> bool[service_code == 1 || service_code == 2])'

out="$(timeout --kill-after=5s 240s "$VERUS_BIN" --edition=2024 --crate-type=lib --cfg inventory_verus "$root/proofID.rs" 2>&1)" || {
    printf '%s\n' "$out"
    echo "FAIL: Verus proof dispatcher did not verify"
    exit 1
}
count="$(
    awk '
        {
            marker = "verification results:: "
            at = index($0, marker)
            if (at == 0) next
            details = substr($0, at + length(marker))
            if (details !~ /^[0-9]+ verified, 0 errors$/) next
            sub(/ verified, 0 errors$/, "", details)
            if (details + 0 >= 120) {
                print details
                exit
            }
        }
    ' <<<"$out"
)"
if [[ -z "$count" ]]; then
    printf '%s\n' "$out"
    echo "FAIL: Verus did not report at least 120 verified obligations with 0 errors"
    exit 1
fi
printf 'PASS AIB24 dispatcher proofs: %s verified, 0 errors\n' "$count"

: "${FLUX_BIN:?Point at the pinned Flux executable}"
flux_out="$(timeout --kill-after=5s 90s "$FLUX_BIN" --edition=2024 --crate-type=lib --crate-name inventory_assessment_aib24 "$root/proofID.rs" 2>&1)" || {
    printf '%s\n' "$flux_out"
    echo "FAIL: Flux proof dispatcher did not check"
    exit 1
}
flux_summary="$(sed -r $'s/\\x1B\\[[0-9;]*m//g' <<<"$flux_out")"
if ! grep -Eq 'summary\. 74 functions processed: 74 checked; 0 trusted; 0 ignored\. [0-9]+ constraints solved\.' <<<"$flux_summary"; then
    printf '%s\n' "$flux_out"
    echo "FAIL: Flux did not check all 74 dispatcher functions with zero trusted and ignored functions"
    exit 1
fi
printf '%s\n' "$flux_out"
