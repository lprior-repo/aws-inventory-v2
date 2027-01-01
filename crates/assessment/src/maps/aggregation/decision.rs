#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(scope_start: int, scope_end: int, source_start: int, source_end: int, next_cursor: int, aggregate: bool, unresolved_summary: int, incomplete_coverage: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct ProjectionStep {
    #[cfg_attr(flux, flux::field(usize[scope_start]))]
    pub scope_start: usize,
    #[cfg_attr(flux, flux::field(usize[scope_end]))]
    pub scope_end: usize,
    #[cfg_attr(flux, flux::field(usize[source_start]))]
    pub source_start: usize,
    #[cfg_attr(flux, flux::field(usize[source_end]))]
    pub source_end: usize,
    #[cfg_attr(flux, flux::field(usize[next_cursor]))]
    pub next_cursor: usize,
    #[cfg_attr(flux, flux::field(bool[aggregate]))]
    pub aggregate: bool,
    #[cfg_attr(flux, flux::field(usize[unresolved_summary]))]
    pub unresolved_summary: usize,
    #[cfg_attr(flux, flux::field(bool[incomplete_coverage]))]
    pub incomplete_coverage: bool,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_admitted_spec(members: int, threshold: int) -> bool {
        members >= threshold
    }

    pub open spec fn projection_step_spec_witness(
        scope_start: usize,
        scope_end: usize,
        threshold: usize,
    ) -> ProjectionStep
        recommends scope_start < scope_end && threshold > 0,
    {
        production_projection_step_spec(scope_start, scope_end, threshold, 0, false).unwrap()
    }

    pub open spec fn production_projection_step_spec(
        scope_start: usize,
        scope_end: usize,
        threshold: usize,
        unresolved_scope_sources: usize,
        incomplete_coverage: bool,
    ) -> Option<ProjectionStep> {
        if scope_start >= scope_end || threshold == 0 {
            None
        } else {
            let member_count = (scope_end as int) - (scope_start as int);
            let aggregate = threshold_admitted_spec(member_count, threshold as int);
            let source_end = if aggregate {
                scope_end
            } else {
                ((scope_start as int) + 1) as usize
            };
            Some(ProjectionStep {
                scope_start,
                scope_end,
                source_start: scope_start,
                source_end,
                next_cursor: source_end,
                aggregate,
                unresolved_summary: if aggregate { unresolved_scope_sources } else { 0 },
                incomplete_coverage,
            })
        }
    }

    pub open spec fn production_partition_from_step_spec(
        step: ProjectionStep,
        threshold: usize,
    ) -> bool {
        step.scope_start < step.scope_end
            && threshold > 0
            && step.source_start == step.scope_start
            && step.source_end > step.scope_start
            && step.source_end <= step.scope_end
            && step.next_cursor == step.source_end
            && step.aggregate == (((step.scope_end as int) - (step.scope_start as int)) >= (threshold as int))
            && if step.aggregate {
                step.source_end == step.scope_end
            } else {
                (step.source_end as int) == (step.scope_start as int) + 1
            }
    }
}

#[cfg_attr(flux, flux::sig(fn(members: usize, threshold: usize) -> bool[members >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == threshold_admitted_spec(members as int, threshold as int)))]
pub(super) fn threshold_admitted(members: usize, threshold: usize) -> bool {
    members >= threshold
}

#[cfg(any(inventory_verus, flux))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
pub(super) fn verify_threshold_boundaries() -> bool {
    !threshold_admitted(319, 320) && threshold_admitted(320, 320) && threshold_admitted(321, 320)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scope_start: usize, scope_end: usize, threshold: usize, unresolved_scope_sources: usize, incomplete_coverage: bool) -> Option<ProjectionStep{v: v.scope_start == scope_start && v.scope_end == scope_end && v.source_start == scope_start && scope_start < v.source_end && v.source_end <= scope_end && v.next_cursor == v.source_end && v.aggregate == (scope_end - scope_start >= threshold) && v.unresolved_summary == (if v.aggregate { unresolved_scope_sources } else { 0 }) && v.incomplete_coverage == incomplete_coverage && ((v.aggregate && v.source_end == scope_end) || (!v.aggregate && v.source_end == scope_start + 1))}>[scope_start < scope_end && threshold > 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == production_projection_step_spec(scope_start, scope_end, threshold, unresolved_scope_sources, incomplete_coverage)))]
pub(super) fn production_projection_step(
    scope_start: usize,
    scope_end: usize,
    threshold: usize,
    unresolved_scope_sources: usize,
    incomplete_coverage: bool,
) -> Option<ProjectionStep> {
    let member_count = scope_end.checked_sub(scope_start)?;
    if scope_start >= scope_end || threshold == 0 {
        return None;
    }
    let aggregate = threshold_admitted(member_count, threshold);
    let source_end = if aggregate {
        scope_end
    } else {
        scope_start.checked_add(1)?
    };
    let unresolved_summary = if aggregate {
        unresolved_scope_sources
    } else {
        0
    };
    Some(ProjectionStep {
        scope_start,
        scope_end,
        source_start: scope_start,
        source_end,
        next_cursor: source_end,
        aggregate,
        unresolved_summary,
        incomplete_coverage,
    })
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(step: &ProjectionStep, threshold: usize) -> bool[step.scope_start < step.scope_end && threshold > 0 && step.source_start == step.scope_start && step.source_start < step.source_end && step.source_end <= step.scope_end && step.next_cursor == step.source_end && step.aggregate == (step.scope_end - step.scope_start >= threshold) && (if step.aggregate { step.source_end == step.scope_end } else { step.source_end - step.source_start == 1 })]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == production_partition_from_step_spec(*step, threshold)))]
pub(super) fn production_partition_conserves_members(
    step: &ProjectionStep,
    threshold: usize,
) -> bool {
    let Some(member_count) = step.scope_end.checked_sub(step.scope_start) else {
        return false;
    };
    if member_count == 0 || threshold == 0 {
        return false;
    }
    let Some(source_count) = step.source_end.checked_sub(step.source_start) else {
        return false;
    };
    step.source_start == step.scope_start
        && step.source_end <= step.scope_end
        && step.next_cursor == step.source_end
        && step.aggregate == (member_count >= threshold)
        && if step.aggregate {
            step.source_end == step.scope_end
        } else {
            source_count == 1
        }
}

#[cfg(inventory_verus)]
#[path = "decision/proofs.rs"]
pub(super) mod proofs;

#[cfg(flux)]
#[path = "decision/flux_proofs.rs"]
pub(super) mod flux_proofs;

#[cfg(any(inventory_verus, flux))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
pub(super) fn verify_grouping_boundaries() -> bool {
    let Some(below) = production_projection_step(0, 319, 320, 7, true) else {
        return false;
    };
    let Some(at) = production_projection_step(0, 320, 320, 7, true) else {
        return false;
    };
    let Some(above) = production_projection_step(0, 321, 320, 7, false) else {
        return false;
    };
    !below.aggregate
        && below.source_start == 0
        && below.source_end == 1
        && below.next_cursor == 1
        && below.unresolved_summary == 0
        && below.incomplete_coverage
        && at.aggregate
        && at.source_start == 0
        && at.source_end == 320
        && at.next_cursor == 320
        && at.unresolved_summary == 7
        && at.incomplete_coverage
        && above.aggregate
        && above.source_start == 0
        && above.source_end == 321
        && above.next_cursor == 321
        && above.unresolved_summary == 7
        && !above.incomplete_coverage
}
