#!/usr/bin/env bash
# Check the transport and persistence models. Negative controls must fail for
# the intended reason, never because of a parse error or exhausted memory.
set -euo pipefail
cd "$(dirname "$0")/.."
jar=$(realpath -e "${TLA2TOOLS_JAR:?Set TLA2TOOLS_JAR to the TLA+ tools jar}")
out=$(mktemp -d "${TMPDIR:-/tmp}/inventory-tlc.XXXXXXXX")
echo "TLC results in $out"
if [[ ${1:-} == --bounded ]]; then
    set -- specs/tla/{credentials-transport,commit-locking,postgres_commit_receipt,postgres_sweep_completion,schema_state,writer_owner} \
        specs/tla/sweep_page_slots/SweepPageSlots_small{,_WF}.cfg \
        specs/tla/commit_lifecycle/CommitLifecycle_{small,batch}.cfg
elif (( $# == 0 )); then
    set -- specs/tla/{credentials-transport,commit-locking,postgres_commit_receipt,postgres_sweep_completion,schema_state,writer_owner,sweep_page_slots,commit_lifecycle}
fi
failures=0
for item in "$@"; do
    if [[ -f $item && $item == *.cfg ]]; then
        dir=$(dirname "$item")
        configs=("$item")
    else
        dir=${item%/}
        configs=("$dir"/*.cfg)
    fi
    for config in "${configs[@]}"; do
        name=$(basename "$config" .cfg)
        case "$name" in
            CommitGate*|ReplayClaims*) module=${name%%.*} ;;
            *) modules=("$dir"/*.tla)
               if (( ${#modules[@]} != 1 )); then echo "Ambiguous module for $config" >&2; exit 2; fi
               module=$(basename "${modules[0]}" .tla) ;;
        esac
        expected=''
        case "$name" in
            TransportAdmission.pass-through-bug.expect-violation) expected=NoStrandedWaiter ;;
            CommitGate.bug_lock_order.expect-violation) expected=deadlock ;;
            CommitGate.bug_no_settle_recheck.expect-violation) expected=NoLostDrain ;;
            CommitGate.detector_reachable.expect-violation) expected=NoAbortReached ;;
            ReplayClaims.bug_unfenced_renew.expect-violation) expected=MutualOwnership ;;
            SchemaInstall_mut_publishfirst) expected=ReadyComplete ;;
            SchemaInstall_mut_overwrite) expected=NoOverwrite ;;
            # The existing WF spec deliberately permits starvation. See
            # SweepPageSlots.tla, FairnessWF versus FairnessSF.
            SweepPageSlots_WF|SweepPageSlots_small_WF) expected=PermitsReturned ;;
            WriterOwner_mut_skip_join) expected=ReturnedImpliesJoined ;;
            EarlySuccess|FinalAttemptReachable|LostAckReachable|RetryLostAck|SkipRollback|EarlyPublish|ExcludedReachable|HistoricalTimestampReach|IgnoreAuthority|IncludeHistory|RollbackReachable)
                expected=$(awk '/^INVARIANTS? / { print $2; exit }' "$config")
                test -n "$expected" ;;
        esac
        work="$out/${dir##*/}-$name"
        mkdir "$work"
        cp "$dir"/*.tla "$config" "$work/"
        status=0
        (cd "$work" && java -XX:+UseParallelGC -XX:ActiveProcessorCount=2 -Xmx1536m -cp "$jar" tlc2.TLC \
            -workers 1 -noGenerateSpecTE -config "$name.cfg" "$module") >"$work/result.log" 2>&1 || status=$?
        log="$work/result.log"
        case "$expected" in
            '') check='Model checking completed. No error has been found.'; code=0 ;;
            deadlock) check='Deadlock reached.'; code=11 ;;
            PermitsReturned) check='Temporal property PermitsReturned was violated.'; code=13 ;;
            NoOverwrite) check="Action property NoOverwrite is violated"; code=13 ;;
            *) check="Invariant $expected is violated"; code=12 ;;
        esac
        if [[ "$status" == "$code" ]] && grep -Fq "$check" "$log"; then
            printf 'PASS %s (%s) %s\n' "$config" "${expected:-positive}" "$(grep 'distinct states found' "$log" | tail -1)"
        else
            echo "FAIL $config (exit $status, expected $code and '$check') $log" >&2
            failures=$((failures + 1))
        fi
    done
done
(( failures == 0 ))
