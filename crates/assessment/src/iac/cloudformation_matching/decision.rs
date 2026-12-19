#[cfg(inventory_verus)]
use self::Decision::*;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Missing,
    Unsupported,
    AmbiguousMapping,
    NoMatch,
    Linked,
    Ambiguous,
    Incomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(physical_id_present: bool, kind_supported: bool, mapping_ambiguous: bool, exact_candidate_count: usize) -> bool[
        physical_id_present && kind_supported && !mapping_ambiguous && exact_candidate_count == 1
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(linkable => ensures
        linkable == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && exact_candidate_count == 1
        ),
    )
)]
pub(crate) fn linkable_candidate(
    physical_id_present: bool,
    kind_supported: bool,
    mapping_ambiguous: bool,
    exact_candidate_count: usize,
) -> bool {
    physical_id_present && kind_supported && !mapping_ambiguous && exact_candidate_count == 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(physical_id_present: bool, kind_supported: bool, mapping_ambiguous: bool, inventory_complete: bool, exact_candidate_count: usize) -> bool[
        physical_id_present
            && kind_supported
            && !mapping_ambiguous
            && !inventory_complete
            && exact_candidate_count == 0
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(incomplete => ensures
        incomplete == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && !inventory_complete
                && exact_candidate_count == 0
        ),
    )
)]
pub(crate) fn incomplete_candidate(
    physical_id_present: bool,
    kind_supported: bool,
    mapping_ambiguous: bool,
    inventory_complete: bool,
    exact_candidate_count: usize,
) -> bool {
    physical_id_present
        && kind_supported
        && !mapping_ambiguous
        && !inventory_complete
        && exact_candidate_count == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        (result is Missing) == !physical_id_present,
        (result is Unsupported) == (physical_id_present && !kind_supported),
        (result is AmbiguousMapping) == (
            physical_id_present && kind_supported && mapping_ambiguous
        ),
        (result is Incomplete) == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && !inventory_complete
                && exact_candidate_count == 0
        ),
        (result is NoMatch) == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && inventory_complete
                && exact_candidate_count == 0
        ),
        (result is Linked) == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && exact_candidate_count == 1
        ),
        (result is Ambiguous) == (
            physical_id_present
                && kind_supported
                && !mapping_ambiguous
                && exact_candidate_count > 1
        ),
    )
)]
pub(crate) fn classify_declaration(
    physical_id_present: bool,
    kind_supported: bool,
    mapping_ambiguous: bool,
    inventory_complete: bool,
    exact_candidate_count: usize,
) -> Decision {
    if !physical_id_present {
        Decision::Missing
    } else if !kind_supported {
        Decision::Unsupported
    } else if mapping_ambiguous {
        Decision::AmbiguousMapping
    } else if incomplete_candidate(
        physical_id_present,
        kind_supported,
        mapping_ambiguous,
        inventory_complete,
        exact_candidate_count,
    ) {
        Decision::Incomplete
    } else if exact_candidate_count == 0 {
        Decision::NoMatch
    } else if linkable_candidate(
        physical_id_present,
        kind_supported,
        mapping_ambiguous,
        exact_candidate_count,
    ) {
        Decision::Linked
    } else {
        Decision::Ambiguous
    }
}
