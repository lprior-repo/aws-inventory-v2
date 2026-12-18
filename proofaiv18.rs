#![forbid(unsafe_code)]

#[path = "crates/assessment/src/maps/html_path/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn production_selection_classification_is_exact(
        source_present: bool,
        target_present: bool,
    ) -> (decision: decision::SelectionDecision)
        ensures
            match decision {
                decision::SelectionDecision::MissingSource => !source_present,
                decision::SelectionDecision::MissingTarget => source_present && !target_present,
                decision::SelectionDecision::Ready => source_present && target_present,
            },
    {
        crate::decision::classify_selection(source_present, target_present)
    }

    fn invalid_source_dominates_missing_target() -> (decision: decision::SelectionDecision)
        ensures decision == decision::SelectionDecision::MissingSource,
    {
        crate::decision::classify_selection(false, false)
    }

    fn valid_selection_is_required_for_path_query(
        source_present: bool,
        target_present: bool,
    ) -> (query_allowed: bool)
        ensures query_allowed == (source_present && target_present),
    {
        match crate::decision::classify_selection(source_present, target_present) {
            decision::SelectionDecision::MissingSource => false,
            decision::SelectionDecision::MissingTarget => false,
            decision::SelectionDecision::Ready => true,
        }
    }

    fn html_output_limit_is_inclusive(actual: usize, maximum: usize) -> (admitted: bool)
        ensures admitted == (actual <= maximum),
    {
        crate::decision::output_within_limit(actual, maximum)
    }

    fn main() {
        let _ = production_selection_classification_is_exact(true, true);
        let _ = invalid_source_dominates_missing_target();
        let _ = valid_selection_is_required_for_path_query(true, false);
        let _ = html_output_limit_is_inclusive(262_144, 262_144);
    }
}

#[cfg(flux)]
#[flux::sig(fn(source_present: bool, target_present: bool) -> decision::SelectionDecision[if !source_present { 0 } else if !target_present { 1 } else { 2 }])]
fn production_selection_contract(
    source_present: bool,
    target_present: bool,
) -> decision::SelectionDecision {
    decision::classify_selection(source_present, target_present)
}

#[cfg(flux)]
#[flux::sig(fn(actual: usize, maximum: usize) -> bool[actual <= maximum])]
fn production_output_limit_contract(actual: usize, maximum: usize) -> bool {
    decision::output_within_limit(actual, maximum)
}

#[cfg(not(inventory_verus))]
fn main() {
    let _ = decision::classify_selection(false, true);
    let _ = decision::output_within_limit(262_144, 262_144);
}
