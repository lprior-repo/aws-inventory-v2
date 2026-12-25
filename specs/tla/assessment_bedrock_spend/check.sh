#!/usr/bin/env bash
set -euo pipefail
: "${TLC_JAR:?Point TLC_JAR at tla2tools.jar}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
run() {
    local cfg="$1" expected="$2" diagnostic="$3" output status
    set +e
    output="$(cd "$work" && timeout --kill-after=10s 300s java -XX:+UseParallelGC -cp "$TLC_JAR" \
        tlc2.TLC -workers 1 -config "$here/$cfg" "$here/AssessmentBedrockSpend.tla" 2>&1)"
    status=$?
    set -e
    if [[ "$status" -ne "$expected" ]] || [[ "$output" != *"$diagnostic"* ]]; then
        printf '%s\n' "$output"
        echo "FAIL $cfg: expected exit $expected and $diagnostic, got $status"
        exit 1
    fi
    printf 'PASS %s: exit %s\n' "$cfg" "$status"
}
run AssessmentBedrockSpend.cfg 0 "Model checking completed"
run AssessmentBedrockSpend.happy.expect-violation.cfg 12 "Error: Invariant NotReachedHappy is violated."
run AssessmentBedrockSpend.failure.expect-violation.cfg 12 "Error: Invariant NotReachedFailure is violated."
run AssessmentBedrockSpend.edge.expect-violation.cfg 12 "Error: Invariant NotReachedEdge is violated."
run AssessmentBedrockSpend.dimensions.expect-violation.cfg 12 "Error: Invariant NotReachedDimensions is violated."
run AssessmentBedrockSpend.recovery.expect-violation.cfg 12 "Error: Invariant NotReachedRecovery is violated."
