#!/usr/bin/env bash
# Requires GNU coreutils `timeout` for bounded captures and descendant cleanup.
set -euo pipefail
umask 077

fixture=$(cd -- "$(dirname -- "$0")" && pwd)
build_dir=${CARGO_TARGET_DIR:-target}
ui_bin=${CMDB_UI_BIN:-$build_dir/fast/cmdb-ui}
harness_bin=${INVENTORY_HARNESS_BIN:-$build_dir/debug/inventory-harness}
artifacts=$(mktemp -d "${CMDB_FRAME_ARTIFACTS:-${TMPDIR:-/tmp}}/cmdb-frame-scale.XXXXXXXX")
frame_seconds=${CMDB_FRAME_SECONDS:-12}
capture_timeout=${CMDB_FRAME_CAPTURE_TIMEOUT_S:-180}
kill_grace=${CMDB_FRAME_CAPTURE_KILL_GRACE_S:-5}
warm_budget=${CMDB_FRAME_WARM_P95_MS:-}
if ! command -v timeout >/dev/null 2>&1; then
    echo "frame-scale.sh requires the timeout command" >&2
    exit 2
fi
for setting in capture_timeout kill_grace; do
    value=${!setting}
    if ! awk -v n="$value" 'BEGIN { exit !(n ~ /^[0-9]+([.][0-9]+)?$/ && n+0 > 0) }'; then
        echo "${setting} must be a positive number of seconds" >&2
        exit 2
    fi
done
if [[ -n $warm_budget ]] && ! awk -v n="$warm_budget" 'BEGIN { exit !(n ~ /^[0-9]+([.][0-9]+)?$/ && n+0 > 0) }'; then
    echo "CMDB_FRAME_WARM_P95_MS must be a positive number of milliseconds" >&2
    exit 2
fi
cache_dir=${CMDB_FRAME_CACHE:-$artifacts/cache}
first_run=cold
if [[ -d $cache_dir && -n $(ls -A -- "$cache_dir") ]]; then
    first_run=existing-cache
fi
export XDG_CACHE_HOME="$cache_dir"
export MAKEPAD_HAL_CACHE_DIR="$cache_dir/makepad-hal"
export MESA_SHADER_CACHE_DIR="$cache_dir"
export MAKEPAD_HAL_BACKEND="${MAKEPAD_HAL_BACKEND:-offscreen}"
export MAKEPAD_TRACE="${MAKEPAD_TRACE:-startup}"
mkdir -p -- "$cache_dir"
printf 'Dense frame artifacts: %s\nCache: %s\n' "$artifacts" "$cache_dir"

for run in "$first_run" warm; do
    mkdir -p -- "$artifacts/$run"
    log="$artifacts/frame-$run.log"
    set +e
    XDG_STATE_HOME="$artifacts/$run/state" "$harness_bin" postgres fixture -- bash -c '
        set -euo pipefail
        psql -v ON_ERROR_STOP=1 -v items=500 -v dense_map=on -f "$1/fixture.sql" > "$2/fixture-base.log"
        psql -v ON_ERROR_STOP=1 -f "$1/binary-tree.sql" > "$2/fixture-tree.log"
        counts=$(psql -v ON_ERROR_STOP=1 -Atc "SELECT (SELECT count(*) FROM inventory.resources) || chr(124) || (SELECT count(*) FROM inventory.edges)")
        if [[ $counts != "500|502" ]]; then
            printf "expected 500 resources and 502 edges; got %s\\n" "$counts" >&2
            exit 1
        fi
        printf "fixture_resources=%s fixture_edges=%s\\n" "${counts%|*}" "${counts#*|}"
        set +e
        timeout --signal=TERM --kill-after="${6}s" "${5}s" \
            "$3" --database-env INVENTORY_POSTGRES_URL --frame-harness "$4"
        status=$?
        set -e
        if (( status == 124 || status == 137 )); then
            echo "frame capture exceeded ${5}s (kill grace ${6}s); fixture cleanup will continue" >&2
        fi
        exit "$status"
    ' bash "$fixture" "$artifacts/$run" "$ui_bin" "$frame_seconds" "$capture_timeout" "$kill_grace" > "$log" 2>&1
    status=$?
    set -e
    if (( status != 0 )); then
        if (( status == 124 || status == 137 )); then
            echo "$run capture exceeded ${capture_timeout}s (kill grace ${kill_grace}s)" >&2
        else
            echo "$run capture failed with status $status" >&2
        fi
        echo "Capture log preserved at: $log" >&2
        tail -n 50 "$log" >&2
        exit 1
    fi
    if grep -Eiq '^\[E\]|panicked at|thread .* panicked|shader.{0,160}(error|failed|failure)|((error|failed|failure).{0,160}shader)' "$log"; then
        echo "$run capture log contains a native error, shader failure, or panic" >&2
        grep -Ein '^\[E\]|panicked at|thread .* panicked|shader.{0,160}(error|failed|failure)|((error|failed|failure).{0,160}shader)' "$log" | head -n 10 >&2 || true
        exit 1
    fi
    report=$(grep -E '^input_resources=500 input_edges=502 .*successful_clicks=3$' "$log" | tail -n 1 || true)
    scene=$(grep -E '^nodes=500 edges=502 ' "$log" | tail -n 1 || true)
    if [[ -z $report || -z $scene ]] || ! grep -Fq 'capture_status="complete"' "$log"; then
        echo "$run capture did not complete with the expected scene and three successful clicks" >&2
        tail -n 50 "$log" >&2
        exit 1
    fi
    printf '%s: %s\n' "$run" "$report"
    grep -E 'FIRST PRESENT ON GLASS|^(gpu=|window_width_height_scale=|harness_start_to_ready_ms=|duration_requested_s=|nodes=|draw_cadence_ms:|gpu_busy_ms:)' "$log"
    if [[ $run == warm && -n $warm_budget ]]; then
        if ! awk -v budget="$warm_budget" '
            /^draw_cadence_ms:/ {
                for (i = 2; i <= NF; i++) {
                    if ($i ~ /^p95=[0-9]+([.][0-9]+)?$/) {
                        measured = substr($i, 5)
                        printf "Warm draw cadence p95 %s ms, budget %s ms\n", measured, budget
                        within_budget = measured+0 <= budget+0
                    }
                }
            }
            END { exit !within_budget }
        ' "$log"; then
            echo "Warm draw cadence failed the requested budget. See $log" >&2
            exit 1
        fi
    fi
done

printf 'Detailed reports: %s/frame-%s.log and %s/frame-warm.log\n' "$artifacts" "$first_run" "$artifacts"
