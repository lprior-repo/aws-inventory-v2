#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn verify_threshold_policy(members: usize, threshold: usize)
        requires threshold > 0,
        ensures super::threshold_admitted_spec(members as int, threshold as int) == ((members as int) >= (threshold as int)),
    {
    }

    proof fn verify_below_threshold_preserves_one_member(
        scope_start: usize,
        scope_end: usize,
        threshold: usize,
        unresolved_scope_sources: usize,
        incomplete_coverage: bool,
    )
        requires scope_start < scope_end,
            (threshold as int) > ((scope_end as int) - (scope_start as int)),
        ensures match super::production_projection_step_spec(
            scope_start,
            scope_end,
            threshold,
            unresolved_scope_sources,
            incomplete_coverage,
        ) {
            Some(step) => !step.aggregate
                && step.scope_start == scope_start
                && step.scope_end == scope_end
                && step.source_start == scope_start
                && (step.source_end as int) == (scope_start as int) + 1
                && (step.next_cursor as int) == (scope_start as int) + 1
                && step.unresolved_summary == 0
                && step.incomplete_coverage == incomplete_coverage,
            None => false,
        },
    {
    }

    proof fn verify_production_projection_step(
        scope_start: usize,
        scope_end: usize,
        threshold: usize,
        unresolved_scope_sources: usize,
        incomplete_coverage: bool,
    )
        requires scope_start < scope_end, threshold > 0,
        ensures match super::production_projection_step_spec(
            scope_start,
            scope_end,
            threshold,
            unresolved_scope_sources,
            incomplete_coverage,
        ) {
            Some(step) => step.scope_start == scope_start
                && step.scope_end == scope_end
                && step.source_start == scope_start
                && step.source_start < step.source_end
                && step.source_end <= scope_end
                && step.next_cursor == step.source_end
                && step.aggregate == (((scope_end as int) - (scope_start as int)) >= (threshold as int))
                && step.unresolved_summary == if step.aggregate { unresolved_scope_sources } else { 0 }
                && step.incomplete_coverage == incomplete_coverage
                && (step.aggregate ==> step.source_end == scope_end)
                && (!step.aggregate ==> (step.source_end as int) == (scope_start as int) + 1),
            None => false,
        },
    {
    }

    proof fn verify_production_partition_conserves_members(
        start: usize,
        end: usize,
        threshold: usize,
    )
        requires start < end, threshold > 0,
        ensures match super::production_projection_step_spec(start, end, threshold, 0, false) {
            Some(step) => super::production_partition_from_step_spec(step, threshold),
            None => false,
        },
    {
        verify_production_projection_step(start, end, threshold, 0, false);
    }
}
