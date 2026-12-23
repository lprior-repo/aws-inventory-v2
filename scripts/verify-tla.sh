#!/usr/bin/env bash
# Run all bounded models, or pass one or more area directories or .cfg files.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
if [[ -n ${TLA2TOOLS_JAR:-} ]]; then
    jar=$(realpath -e "$TLA2TOOLS_JAR")
    run_tlc=(java -cp "$jar" tlc2.TLC)
else
    command -v tlc >/dev/null || { echo "verify-tla: tlc not on PATH" >&2; exit 2; }
    run_tlc=(tlc)
fi
if [[ ${1:-} == --bounded ]]; then
    set -- specs/tla/{credentials-transport,cold_start_priority,sweep_scheduler,sparse_pagination,commit-locking,postgres_commit_receipt,postgres_sweep_completion,schema_state,writer_owner,endpoint_lease_cache,projection_batch_accounting,projection_outbox_capacity} \
        specs/tla/inventory-writer/WriterRouting*.cfg \
        specs/tla/sweep_page_slots/SweepPageSlots_small{,_WF}.cfg \
        specs/tla/commit_lifecycle/CommitLifecycle_{small,batch}.cfg
fi
export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:--Xmx4g -XX:+UseParallelGC}"
workers="${TLC_WORKERS:-4}"
# Each area keeps its own witnesses.tsv so a stale branch can only bring back
# rows for areas it touched. A revived shared manifest means a rebase kept it.
[[ ! -e specs/tla/witnesses.tsv ]] ||
    { echo "verify-tla: specs/tla/witnesses.tsv is retired; move its rows to specs/tla/<area>/witnesses.tsv" >&2; exit 2; }
for manifest in specs/tla/*/witnesses.tsv; do
    [[ -f $manifest ]] || continue
    area=${manifest%/witnesses.tsv}
    while IFS=$'\t' read -r config code reason || [[ -n $config ]]; do
        [[ $config == '#'* ]] && continue
        if [[ $config == */* || ! -f $area/$config || ! $code =~ ^(0|1[123])$ || -z $reason ]]; then
            echo "verify-tla: invalid witness for $area/$config" >&2
            exit 2
        fi
        if [[ $code == 0 && $config == *.expect-violation.cfg ]]; then
            echo "verify-tla: expect-violation witness cannot declare exit 0: $area/$config" >&2
            exit 2
        fi
    done < "$manifest"
    awk -F '\t' '!/^#/ && (NF != 3 || seen[$1]++) {exit 1}' "$manifest" ||
        { echo "verify-tla: duplicate or malformed witness in $manifest" >&2; exit 2; }
done

# A few areas predate the Module.variant.cfg convention. Resolve each of
# these explicitly when multiple specs share a directory. Never run a TTrace.
module_for() {
    local dir=$1 base=$2 stem=${2%%.*} file
    if [[ -f "$dir/$stem.tla" && $stem != *_TTrace_* ]]; then
        echo "$stem"
        return
    fi
    case "${dir##*/}/$base" in
        control_job_lifecycle/Status*) echo ControlStatusObservation ;;
        control_job_lifecycle/Safety|control_job_lifecycle/Liveness) echo ControlJobLifecycle ;;
        memory_queue/RegionExclusion*) echo RegionExclusionSummary ;;
        resource_observation/Cfg_*|resource_observation/Fixed_Bugs|resource_observation/Guarded_*|resource_observation/ReachDeletion) echo ResourceObservation ;;
        saved_workspace/limit_*) echo WorkspaceLoadLimit ;;
        saved_workspace/good|saved_workspace/nocas|saved_workspace/torn) echo SavedWorkspace ;;
        snapshot_temp_owner/Retry*) echo SnapshotRetryAdmission ;;
        *)
            local -a modules=() matches=()
            for file in "$dir"/*.tla; do
                [[ -f $file && $file != *_TTrace_* ]] || continue
                stem=${file##*/}
                stem=${stem%.tla}
                modules+=("$stem")
                if [[ $base == "$stem"* ]]; then matches+=("$stem"); fi
            done
            if (( ${#modules[@]} == 1 )); then echo "${modules[0]}"
            elif (( ${#matches[@]} == 1 )); then echo "${matches[0]}"
            else return 1
            fi ;;
    esac
}

if [ "$#" -eq 0 ]; then set -- specs/tla/*/; fi
paths=$(find "$@" -maxdepth 1 -type f -name '*.cfg' | LC_ALL=C sort -u)
[[ -n $paths ]] || { echo "verify-tla: no configs under $*" >&2; exit 2; }

failed=0
while IFS= read -r cfg; do
    dir=$(dirname "$cfg")
    base=$(basename "$cfg" .cfg)
    key="${dir##*/}/$base.cfg"
    if ! module=$(module_for "$dir" "$base") || [[ ! -f "$dir/$module.tla" ]]; then
        echo "FAIL $cfg (no unambiguous module)"
        failed=1
        continue
    fi
    meta="target/tla/${key%.cfg}"
    log="$meta.log"
    mkdir -p "$meta"
    status=0
    (cd "$dir" && "${run_tlc[@]}" -workers "$workers" -cleanup -metadir "$root/$meta" \
        -teSpecOutDir "$root/$meta" -config "$base.cfg" "$module.tla") >"$log" 2>&1 || status=$?
    diagnostic=$(grep -m1 '^Error:' "$log" || true)
    expected=
    if [[ -f $dir/witnesses.tsv ]]; then
        expected=$(awk -F '\t' -v key="$base.cfg" '$1 == key {print $2 " Error: " $3}' "$dir/witnesses.tsv")
    fi
    if [[ -n $expected ]]; then
        if [[ ${expected%% *} == 0 ]]; then
            if [[ $status == 0 ]] && grep -Fq 'Model checking completed. No error has been found.' "$log"; then
                echo "ok   $cfg (exit 0; witness label: ${expected#0 Error: })"
                continue
            fi
        elif [[ "$status $diagnostic" == "$expected" ]]; then
            echo "ok   $cfg (expected witness: ${diagnostic#Error: })"
            continue
        fi
    elif [[ $base == *.expect-violation ]]; then
        echo "FAIL $cfg (missing witness manifest entry)"
        failed=1
        continue
    elif [[ $status == 0 ]] && grep -Fq 'Model checking completed. No error has been found.' "$log"; then
        states=$(grep -Eo '[0-9,]+ distinct states found' "$log" | tail -1 || true)
        echo "ok   $cfg (${states:-states unknown})"
        continue
    fi
    echo "FAIL $cfg (exit $status; $diagnostic see $log)"
    failed=1
done <<< "$paths"
exit "$failed"
