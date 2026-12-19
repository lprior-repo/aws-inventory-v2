#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/report/compose/decision.rs"]
mod production_composition_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn selected_and_safe_projection_cardinality_agree(selected: usize, projected: usize)
        -> (matches: bool)
        ensures matches == (selected == projected)
    {
        production_composition_decision::parallel_rows_match(selected, projected)
    }

    fn selected_projection_positions_stay_inside_source(position: usize, source_len: usize)
        -> (valid: bool)
        ensures valid == (position < source_len)
    {
        production_composition_decision::projection_position_valid(0, position, source_len)
    }

    fn selected_projection_preserves_exact_order(
        selected: usize,
        projected: usize,
        ordered: bool,
        same_view: bool,
    ) -> (matches: bool)
        ensures matches == (selected == projected && ordered && same_view)
    {
        production_composition_decision::stable_projection_matches(
            selected,
            projected,
            ordered,
            same_view,
        )
    }

    fn filtered_composition_preserves_coverage_state(source: bool, presented: bool)
        -> (preserved: bool)
        ensures preserved == (source == presented)
    {
        production_composition_decision::coverage_is_preserved(source, presented)
    }

    fn redaction_never_accepts_an_absent_identifier(same: bool, redacted: bool)
        -> (matches: bool)
        ensures !matches
    {
        production_composition_decision::safe_identifier_matches(false, same, redacted)
    }

    fn accepted_safe_identifier_is_same_or_redacted(
        present: bool,
        same: bool,
        redacted: bool,
    ) -> (matches: bool)
        ensures matches ==> (same || redacted)
    {
        production_composition_decision::safe_identifier_matches(present, same, redacted)
    }

    fn associated_row_belongs_to_its_section(
        owner: u32,
        section: u32,
        same_presentation: bool,
    ) -> (owned: bool)
        ensures owned ==> (owner == section && same_presentation)
    {
        production_composition_decision::row_owned_by_section(
            owner,
            section,
            same_presentation,
        )
    }
}
