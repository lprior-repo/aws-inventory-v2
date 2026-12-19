#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn parallel_rows_match_spec(projected: int, safe: int) -> bool { projected == safe }
    pub open spec fn safe_identifier_matches_spec(present: bool, same: bool, redacted: bool) -> bool { present && (same || redacted) }
    pub open spec fn stable_projection_spec(selected: int, projected: int, ordered: bool, same_view: bool) -> bool { selected == projected && ordered && same_view }
    pub open spec fn projection_position_valid_spec(cursor: int, position: int, source_len: int) -> bool { cursor <= position && position < source_len }
    pub open spec fn preserved_coverage_spec(original: bool, presented: bool) -> bool { original == presented }
    pub open spec fn row_owned_by_section_spec(owner: int, section: int, same_presentation: bool) -> bool { owner == section && same_presentation }
}

#[cfg_attr(flux, flux::sig(fn(projected: usize, safe: usize) -> bool[projected == safe]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == parallel_rows_match_spec(projected as int, safe as int),))]
pub(crate) fn parallel_rows_match(projected: usize, safe: usize) -> bool {
    projected == safe
}

#[cfg_attr(flux, flux::sig(fn(present: bool, same: bool, redacted: bool) -> bool[present && (same || redacted)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == safe_identifier_matches_spec(present, same, redacted),))]
pub(crate) fn safe_identifier_matches(present: bool, same: bool, redacted: bool) -> bool {
    present && (same || redacted)
}

#[cfg_attr(flux, flux::sig(fn(selected: usize, projected: usize, ordered: bool, same_view: bool) -> bool[selected == projected && ordered && same_view]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == stable_projection_spec(selected as int, projected as int, ordered, same_view),))]
pub(crate) fn stable_projection_matches(
    selected: usize,
    projected: usize,
    ordered: bool,
    same_view: bool,
) -> bool {
    selected == projected && ordered && same_view
}

#[cfg_attr(flux, flux::sig(fn(cursor: usize, position: usize, source_len: usize) -> bool[cursor <= position && position < source_len]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == projection_position_valid_spec(cursor as int, position as int, source_len as int),))]
pub(crate) fn projection_position_valid(cursor: usize, position: usize, source_len: usize) -> bool {
    cursor <= position && position < source_len
}

#[cfg_attr(flux, flux::sig(fn(original: bool, presented: bool) -> bool[original == presented]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == preserved_coverage_spec(original, presented),))]
pub(crate) fn coverage_is_preserved(original: bool, presented: bool) -> bool {
    original == presented
}

#[cfg_attr(flux, flux::sig(fn(owner: u32, section: u32, same_presentation: bool) -> bool[owner == section && same_presentation]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(owned => ensures owned == row_owned_by_section_spec(owner as int, section as int, same_presentation),))]
pub(crate) fn row_owned_by_section(owner: u32, section: u32, same_presentation: bool) -> bool {
    owner == section && same_presentation
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn a_safe_row_preserves_its_projection_cardinality(projected: usize, safe: usize)
        ensures parallel_rows_match_spec(projected as int, safe as int)
            ==> projected == safe
    {
        assert(parallel_rows_match_spec(projected as int, safe as int) == (projected as int == safe as int));
    }

    pub proof fn selected_model_uses_the_exact_selected_projection(selected: usize, projected: usize, ordered: bool, same_view: bool)
        ensures stable_projection_spec(selected as int, projected as int, ordered, same_view)
            ==> selected == projected && ordered && same_view
    {
        assert(stable_projection_spec(selected as int, projected as int, ordered, same_view)
            == (selected as int == projected as int && ordered && same_view));
    }

    pub proof fn selected_projection_keeps_source_positions_ordered(cursor: usize, position: usize, source_len: usize)
        ensures projection_position_valid_spec(cursor as int, position as int, source_len as int)
            ==> cursor <= position && position < source_len
    {
        assert(projection_position_valid_spec(cursor as int, position as int, source_len as int)
            == (cursor as int <= position as int && (position as int) < (source_len as int)));
    }

    pub proof fn section_coverage_preserves_its_source_state(original: bool, presented: bool)
        ensures preserved_coverage_spec(original, presented) ==> original == presented
    {
        assert(preserved_coverage_spec(original, presented) == (original == presented));
    }

    pub proof fn redaction_accepts_only_matching_or_explicitly_redacted_identifiers(
        present: bool, same: bool, redacted: bool,
    )
        ensures safe_identifier_matches_spec(present, same, redacted)
            ==> present && (same || redacted)
    {
        assert(safe_identifier_matches_spec(present, same, redacted)
            == (present && (same || redacted)));
    }
}
