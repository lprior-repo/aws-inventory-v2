#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, partial: bool, unavailable: bool)
        -> u8[if unavailable { 2 } else if partial { 1 } else if complete { 0 } else { 3 }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if unavailable { 2u8 } else if partial { 1u8 } else if complete { 0u8 } else { 3u8 },
))]
pub(crate) fn section_status_code(complete: bool, partial: bool, unavailable: bool) -> u8 {
    match (complete, partial, unavailable) {
        (_, _, true) => 2,
        (_, true, false) => 1,
        (true, false, false) => 0,
        _ => 3,
    }
}

pub(crate) fn section_status_text(code: u8) -> &'static str {
    match code {
        0 => "complete",
        1 => "partial",
        2 => "unavailable",
        _ => "unknown",
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(code: u8) -> bool[code != 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (code != 0),))]
pub(crate) fn section_status_requires_row(code: u8) -> bool {
    code != 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(eligible: bool, observed: bool) -> bool[eligible && observed])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (eligible && observed),))]
pub(crate) fn resource_is_complete(eligible: bool, observed: bool) -> bool {
    eligible && observed
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn admitted_output_length_spec(
        existing_bytes: usize,
        additional_bytes: usize,
        limit: usize,
    ) -> Option<usize> {
        let total = existing_bytes as int + additional_bytes as int;
        if total <= usize::MAX as int && total <= limit as int {
            Some(total as usize)
        } else {
            None
        }
    }

    pub open spec fn resource_is_complete_spec(eligible: bool, observed: bool) -> bool {
        eligible && observed
    }

    pub open spec fn section_status_requires_row_spec(code: u8) -> bool {
        code != 0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == admitted_output_length_spec(existing_bytes, additional_bytes, limit),
))]
pub(crate) fn admitted_output_length(
    existing_bytes: usize,
    additional_bytes: usize,
    limit: usize,
) -> Option<usize> {
    if existing_bytes > limit || additional_bytes > limit.saturating_sub(existing_bytes) {
        return None;
    }
    super::super::field::decision::checked_sum(existing_bytes, additional_bytes, limit)
}

#[cfg(inventory_verus)]
verus! {
    proof fn row_coverage_preserves_resource_evidence()
        ensures
            resource_is_complete_spec(true, true),
            resource_is_complete_spec(false, true) == false,
            resource_is_complete_spec(true, false) == false,
            resource_is_complete_spec(false, false) == false,
    {
    }

    proof fn incomplete_sections_retain_their_status()
        ensures
            !section_status_requires_row_spec(0),
            section_status_requires_row_spec(1),
            section_status_requires_row_spec(2),
            section_status_requires_row_spec(3),
    {
    }

    proof fn checked_add_rejects_overflow()
        ensures admitted_output_length_spec(usize::MAX, 1, usize::MAX).is_none(),
    {
    }

    proof fn checked_add_accepts_exact_limit()
        ensures admitted_output_length_spec(4, 6, 10) == Some(10),
    {
    }

    proof fn checked_add_rejects_limit_plus_one()
        ensures admitted_output_length_spec(4, 7, 10).is_none(),
    {
    }

    proof fn rejected_size_allows_recovery()
        ensures
            admitted_output_length_spec(4, 7, 10).is_none(),
            admitted_output_length_spec(4, 5, 10) == Some(9),
            admitted_output_length_spec(usize::MAX, 1, usize::MAX).is_none(),
    {
    }
}
