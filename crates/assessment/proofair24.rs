#[path = "src/report/compose/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub fn air24_production_row_ownership(owner: u32, section: u32, same_presentation: bool) -> (result: bool)
        requires owner == section && same_presentation
        ensures result
    {
        production_decision::row_owned_by_section(owner, section, same_presentation)
    }

    pub fn air24_production_projection_order(cursor: usize, position: usize, source_len: usize) -> (result: bool)
        requires cursor <= position && position < source_len
        ensures result
    {
        production_decision::projection_position_valid(cursor, position, source_len)
    }
    pub fn air24_rejects_foreign_section_ownership(owner: u32, section: u32, same_presentation: bool) -> (result: bool)
        requires owner != section
        ensures result == (owner == section && same_presentation)
    {
        production_decision::row_owned_by_section(owner, section, same_presentation)
    }

    pub fn air24_rejects_invalid_source_order(cursor: usize, position: usize, source_len: usize) -> (result: bool)
        requires position < cursor || position >= source_len
        ensures result == (cursor <= position && position < source_len)
    {
        production_decision::projection_position_valid(cursor, position, source_len)
    }

    pub fn air24_rejects_misaligned_presentation(projected: usize, safe: usize) -> (result: bool)
        requires projected != safe
        ensures result == (projected == safe)
    {
        production_decision::parallel_rows_match(projected, safe)
    }

    pub fn air24_production_identifier_safe(present: bool, same: bool, redacted: bool) -> (result: bool)
        ensures result == (present && (same || redacted))
    {
        production_decision::safe_identifier_matches(present, same, redacted)
    }

    pub fn air24_production_stable_projection(selected: usize, projected: usize, ordered: bool, same_view: bool) -> (result: bool)
        ensures result == (selected == projected && ordered && same_view)
    {
        production_decision::stable_projection_matches(selected, projected, ordered, same_view)
    }

    pub fn air24_production_coverage_preserved(original: bool, presented: bool) -> (result: bool)
        ensures result == (original == presented)
    {
        production_decision::coverage_is_preserved(original, presented)
    }
}
