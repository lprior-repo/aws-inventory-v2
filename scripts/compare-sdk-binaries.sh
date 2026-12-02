#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'usage: %s <compile-profile> <prior-binary-absolute-path>\n' "$0" >&2
    printf 'Current candidate is built in that profile; identical INVENTORY_FLEET_PROBE_* variables feed both.\n' >&2
    exit 2
}

[[ "$#" == 2 ]] || usage
profile="$1"
prior_binary="$2"
[[ "$prior_binary" == /* && -x "$prior_binary" ]] || usage
[[ "$profile" == "release" ]] || { printf 'the checked-in prior binary is a release artifact; use release for both candidates\n' >&2; exit 2; }

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
(cd -- "$repo_root" && cargo build --locked --profile "$profile" --features fleet --bin aws-inventory)
new_binary="$repo_root/target/$profile/aws-inventory"
[[ -x "$new_binary" && "$prior_binary" != "$new_binary" ]] || usage
results="$(mktemp -d "${TMPDIR:-/tmp}/sdk-parity.XXXXXXXX")"
trap 'rm -rf -- "$results"' EXIT


run_candidate() {
    local label="$1"
    local binary="$2"
    local status=0
    printf '{"candidate":"%s","compile_profile":"%s","binary":"%s"}\n' "$label" "$profile" "$binary"
    if (
        cd -- "$repo_root"
        INVENTORY_FLEET_PROBE_BINARY="$binary" \
            cargo run --locked -p inventory-harness --bin inventory-harness -- \
            postgres fixture -- cargo test --locked --features fleet --test integration \
            fleet_e2e::fleet_throughput_probe -- --ignored --exact --test-threads=1 --nocapture
    ) >"$results/$label.log" 2>&1; then
        status=0
    else
        status=$?
    fi
    cat -- "$results/$label.log"
    return "$status"
}

prior_status=0
if run_candidate prior "$prior_binary"; then
    :
else
    prior_status=$?
fi
new_status=0
if run_candidate new "$new_binary"; then
    :
else
    new_status=$?
fi

for candidate in prior new; do
    while IFS= read -r line; do
        [[ "$line" == *'"probe_observation":'* ]] || continue
        printf '{"candidate":"%s","observation":%s}\n' "$candidate" "$line"
    done <"$results/$candidate.log"
done

if [[ "$prior_status" != 0 || "$new_status" != 0 ]]; then
    printf 'fleet probe exits: prior=%s new=%s; raw observations are above\n' \
        "$prior_status" "$new_status" >&2
    exit 1
fi
