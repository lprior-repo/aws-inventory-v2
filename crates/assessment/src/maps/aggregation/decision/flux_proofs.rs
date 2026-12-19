#[cfg(flux)]
use super::{ProjectionStep, production_projection_step};

#[cfg(flux)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scope_start: usize, scope_end: usize, threshold: usize, unresolved: usize, incomplete: bool) -> Option<ProjectionStep{v: v.scope_start == scope_start && v.scope_end == scope_end && v.source_start == scope_start && v.source_end == (if scope_end - scope_start >= threshold { scope_end } else { scope_start + 1 }) && v.next_cursor == v.source_end && v.aggregate == (scope_end - scope_start >= threshold) && v.unresolved_summary == (if v.aggregate { unresolved } else { 0 }) && v.incomplete_coverage == incomplete}>[scope_start < scope_end && threshold > 0]))]
pub(super) fn verify_projection_contract(
    scope_start: usize,
    scope_end: usize,
    threshold: usize,
    unresolved: usize,
    incomplete: bool,
) -> Option<ProjectionStep> {
    production_projection_step(scope_start, scope_end, threshold, unresolved, incomplete)
}
