#!/usr/bin/env bash
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
: "${FLUX_BIN:?Point FLUX_BIN at the pinned Flux executable}"
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

"$root/specs/verus/assessment_aib24/run.sh"
"$root/specs/flux/assessment_aib24/run.sh"
