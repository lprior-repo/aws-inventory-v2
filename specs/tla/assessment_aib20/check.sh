#!/usr/bin/env bash
# Verifies the aib20 aggregate cost-trend TLA+ model with TLC, then reproduces the
# documented witness violations so a vacuous invariant set cannot pass.
#
#   TLC_JAR=/path/to/tla2tools.jar specs/tla/assessment_aib20/check.sh
set -euo pipefail
: "${TLC_JAR:?Point TLC_JAR at tla2tools.jar}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

run() { # cfg expected_exit expected_diag
    local out exit_code
    set +e
    out="$(cd "$work" && timeout --kill-after=10s 300s java -XX:+UseParallelGC -cp "$TLC_JAR" \
        tlc2.TLC -workers auto -config "$here/$1" "$here/CostTrendAib20.tla" 2>&1)"
    exit_code=$?
    set -e
    if [[ "$exit_code" -ne "$2" ]]; then
        printf '%s\n' "$out"; echo "FAIL $1: expected TLC exit $2, got $exit_code"; exit 1
    fi
    if ! grep -q "$3" <<<"$out"; then
        printf '%s\n' "$out"; echo "FAIL $1: expected diagnostic '$3'"; exit 1
    fi
    echo "PASS $1: exit $exit_code matches witnesses.tsv"
}

run CostTrendAib20.cfg 0 "Model checking completed"
run CostTrendAib20.happy.expect-violation.cfg 12 "Error: Invariant NotReachedHappy is violated."
run CostTrendAib20.edge.expect-violation.cfg 12 "Error: Invariant NotReachedEdge is violated."
run CostTrendAib20.failure.expect-violation.cfg 12 "Error: Invariant NotReachedFailure is violated."
run CostTrendAib20.missing-costs.expect-violation.cfg 12 "Error: Invariant NotReachedMissingWithCosts is violated."
run CostTrendAib20.zero-net-gap.expect-violation.cfg 12 "Error: Invariant NotReachedZeroNetGapRejection is violated."

echo "assessment_aib20: TLC model checked, 5 witnesses reproduced"
