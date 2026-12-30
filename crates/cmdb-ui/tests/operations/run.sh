#!/usr/bin/env bash
set -euo pipefail
umask 077

fixture=$(cd -- "$(dirname -- "$0")" && pwd)
default_bin_dir=${CARGO_TARGET_DIR:-target}/debug
ui_bin=${CMDB_UI_BIN:-$default_bin_dir/cmdb-ui}
harness_bin=${INVENTORY_HARNESS_BIN:-$default_bin_dir/inventory-harness}
artifacts=$(mktemp -d "${CMDB_OPERATIONS_ARTIFACTS:-${TMPDIR:-/tmp}}/cmdb-operations.XXXXXXXX")

export XDG_STATE_HOME="$artifacts/state"
export CMDB_UI_RECORDS=checks
export CMDB_UI_START_VIEW=inventory
export MAKEPAD_HAL_BACKEND="${MAKEPAD_HAL_BACKEND:-offscreen}"
export MAKEPAD_HAL_SNAPSHOTS="$artifacts/snapshots"
export MAKEPAD_HAL_FIRST_FRAME_S="${MAKEPAD_HAL_FIRST_FRAME_S:-35}"
export MAKEPAD_HAL_STEP_TIMEOUT_MS="${MAKEPAD_HAL_STEP_TIMEOUT_MS:-12000}"
mkdir -p -- "$XDG_STATE_HOME" "$MAKEPAD_HAL_SNAPSHOTS"
printf 'CMDB operations fixture artifacts: %s\n' "$artifacts"
select_all_modifier=ctrl
if [[ "$(uname -s)" == Darwin ]]; then
    select_all_modifier=cmd
fi
for script in "$fixture"/*.makepad; do
    script_name=${script##*/}
    sed -E "s/^(key [^ ]+) ctrl$/\\1 $select_all_modifier/" "$script" > "$artifacts/$script_name"
done

"$harness_bin" postgres fixture -- bash -c '
    set -euo pipefail
    psql -v ON_ERROR_STOP=1 -v items=1201 -v dense_map=off -f "$1/fixture.sql" > "$2/fixture.log"
    for scenario in operator restart library; do
        log="$2/$scenario.log"
        if ! MAKEPAD_HAL_SCRIPT="$2/$scenario.makepad" "$3" \
            --database-env INVENTORY_POSTGRES_URL > "$log" 2>&1; then
            tail -n 30 "$log" >&2
            exit 1
        fi
        result=$(awk '\''/"summary":true,"ok":true/ { line = $0 } END { print line }'\'' "$log")
        if [[ -z "$result" ]] || grep -Eq "^\[E\]|panicked at" "$log"; then
            tail -n 30 "$log" >&2
            exit 1
        fi
        printf "%s: %s\n" "$scenario" "$result"
    done
' bash "$fixture" "$artifacts" "$ui_bin"

"$harness_bin" postgres fixture -- bash -c '
    set -euo pipefail
    psql -v ON_ERROR_STOP=1 -v items=1201 -v dense_map=off -f "$1/fixture.sql" > "$2/fixture.log"
    psql -v ON_ERROR_STOP=1 -f "$1/topology.sql" > "$2/topology-fixture.log"
    log="$2/topology.log"
    if ! MAKEPAD_HAL_SCRIPT="$2/topology.makepad" "$3" \
        --database-env INVENTORY_POSTGRES_URL > "$log" 2>&1; then
        tail -n 40 "$log" >&2
        exit 1
    fi
    result=$(awk '\''/"summary":true,"ok":true/ { line = $0 } END { print line }'\'' "$log")
    if [[ -z "$result" ]] || grep -Eq "^\[E\]|panicked at" "$log"; then
        tail -n 40 "$log" >&2
        exit 1
    fi
    printf "topology: %s\n" "$result"
' bash "$fixture" "$artifacts" "$ui_bin"

"$harness_bin" postgres fixture -- bash -c '
    set -euo pipefail
    psql -v ON_ERROR_STOP=1 -v items=1201 -v dense_map=off -f "$1/fixture.sql" > "$2/fixture.log"
    psql -v ON_ERROR_STOP=1 -f "$1/topology.sql" > "$2/polish-fixture.log"
    for scenario in polish polish-b; do
        log="$2/$scenario.log"
        if ! MAKEPAD_HAL_SCRIPT="$2/$scenario.makepad" "$3" \
            --database-env INVENTORY_POSTGRES_URL > "$log" 2>&1; then
            tail -n 40 "$log" >&2
            exit 1
        fi
        result=$(awk '\''/"summary":true,"ok":true/ { line = $0 } END { print line }'\'' "$log")
        if [[ -z "$result" ]] || grep -Eq "^\[E\]|panicked at" "$log"; then
            tail -n 40 "$log" >&2
            exit 1
        fi
        printf "%s: %s\n" "$scenario" "$result"
    done
' bash "$fixture" "$artifacts" "$ui_bin"

"$harness_bin" postgres fixture -- bash -c '
    set -euo pipefail
    psql -v ON_ERROR_STOP=1 -v items=60 -v dense_map=off -f "$1/fixture.sql" > "$2/ontology-fixture.log"
    psql -v ON_ERROR_STOP=1 -f "$1/ontology.sql" > "$2/ontology-data.log"
    for scenario in deployed-default deployed-estate raw-records ontology ontology-schema ontology-tour; do
        log="$2/$scenario.log"
        launch=("$3")
        case "$scenario" in
            deployed-default) launch=(env -u CMDB_UI_RECORDS -u CMDB_UI_START_VIEW "$3") ;;
            deployed-estate) launch=(env CMDB_UI_RECORDS=deployed-only CMDB_UI_START_VIEW=estate "$3") ;;
            raw-records) launch=(env -u CMDB_UI_START_VIEW CMDB_UI_RECORDS=all "$3") ;;
        esac
        if ! MAKEPAD_HAL_SCRIPT="$2/$scenario.makepad" "${launch[@]}" \
            --database-env INVENTORY_POSTGRES_URL > "$log" 2>&1; then
            tail -n 40 "$log" >&2
            exit 1
        fi
        result=$(awk '\''/"summary":true,"ok":true/ { line = $0 } END { print line }'\'' "$log")
        if [[ -z "$result" ]] || grep -Eq "^\[E\]|panicked at" "$log"; then
            tail -n 40 "$log" >&2
            exit 1
        fi
        printf "%s: %s\n" "$scenario" "$result"
    done
' bash "$fixture" "$artifacts" "$ui_bin"

"$harness_bin" postgres fixture -- bash -c '
    set -euo pipefail
    psql -v ON_ERROR_STOP=1 -v items=1201 -v dense_map=off -f "$1/fixture.sql" > "$2/fixture.log"
    psql -v ON_ERROR_STOP=1 -f "$1/topology.sql" > "$2/estate-scope-fixture.log"
    log="$2/estate-scope.log"
    if ! MAKEPAD_HAL_SCRIPT="$2/estate-scope.makepad" "$3" \
        --database-env INVENTORY_POSTGRES_URL > "$log" 2>&1; then
        tail -n 40 "$log" >&2
        exit 1
    fi
    result=$(awk '\''/"summary":true,"ok":true/ { line = $0 } END { print line }'\'' "$log")
    if [[ -z "$result" ]] || grep -Eq "^\[E\]|panicked at" "$log"; then
        tail -n 40 "$log" >&2
        exit 1
    fi
    printf "estate-scope: %s\n" "$result"
' bash "$fixture" "$artifacts" "$ui_bin"

# A negative assertion needs a real snapshot and a successful no-match search.
assert_snapshot_omits() {
    local snapshot=$1 pattern=$2 message=$3 status
    if [[ ! -f "$snapshot" || ! -s "$snapshot" || ! -r "$snapshot" ]]; then
        printf 'Missing, empty, or unreadable snapshot: %s\n' "$snapshot" >&2
        return 1
    fi
    if grep -En -- "$pattern" "$snapshot"; then
        printf '%s\n' "$message" >&2
        return 1
    else
        status=$?
        if [[ "$status" -ne 1 ]]; then
            printf 'Could not inspect snapshot: %s (grep status %s)\n' "$snapshot" "$status" >&2
            return 1
        fi
    fi
}

for surface in overview inventory; do
    assert_snapshot_omits "$MAKEPAD_HAL_SNAPSHOTS/deployed-default-$surface.txt" \
        'button "(✓ )?(All|Metadata|Unclassified)"' \
        "Expected deployed-only controls on $surface"
done

assert_snapshot_omits "$MAKEPAD_HAL_SNAPSHOTS/deployed-direct-estate.txt" \
    'button "(12k view|Show all)"' "Deployed Estate should use the full map"

map_snapshot="$artifacts/snapshots/connection-map-focus.txt"
assert_snapshot_omits "$map_snapshot" \
    'static_text "(ACCOUNTS|Resource explorer)"' \
    "map focus should hide the facet rail and resource-explorer header"

for width in wide compact; do
    snapshot="$MAKEPAD_HAL_SNAPSHOTS/collection-summary-$width.txt"
    if ! grep -Fq 'button "Technical details"' "$snapshot" ||
        ! grep -Fq 'button "Reload results"' "$snapshot" ||
        grep -Eq 'API checks|DNS failures|HTTP 404|sweep-24|DescribeInstances|STORED RECORDS|hidden-sentinel' "$snapshot"; then
        echo "Expected plain-language collection summary at $width width" >&2
        exit 1
    fi
done

python3 "$fixture/verify-metric-snapshots.py" \
    "$MAKEPAD_HAL_SNAPSHOTS/fleet-compact.txt" \
    "$MAKEPAD_HAL_SNAPSHOTS/fleet-operations.txt" \
    "$MAKEPAD_HAL_SNAPSHOTS/excluded-wide.txt" \
    "$MAKEPAD_HAL_SNAPSHOTS/dns-wide.txt" \
    "$MAKEPAD_HAL_SNAPSHOTS/excluded-compact.txt" \
    "$MAKEPAD_HAL_SNAPSHOTS/dns-compact.txt"

awk '
    /static_text "1,131"/ && $4 ~ /^[0-9]+,[0-9]+$/ {
        split($4, xy, ",")
        split($5, wh, "x")
        visible = (xy[1] + wh[1] <= 955 && xy[2] + wh[2] <= 519)
    }
    END { if (!visible) exit 1 }
' "$MAKEPAD_HAL_SNAPSHOTS/stale-compact.txt" || {
    echo "Compact collection status clips the isolated record count" >&2
    exit 1
}
