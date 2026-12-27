#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
: "${TLC_JAR:?Point TLC_JAR at tla2tools.jar}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

"$root/specs/verus/assessment_aib20/run.sh"
"$root/specs/tla/assessment_aib20/check.sh"
