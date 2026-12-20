#!/usr/bin/env bash
# Verus check for the aib20 aggregate cost-trend decision proof.
# See specs/verus/assessment_aib20/run.sh (VERUS_BIN) and
# specs/tla/assessment_aib20/check.sh (TLC_JAR).
#
#   moon run :formal-assessment-aib20
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
: "${TLC_JAR:?Point TLC_JAR at tla2tools.jar}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

"$root/specs/verus/assessment_aib20/run.sh"
"$root/specs/tla/assessment_aib20/check.sh"
