#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FieldDecision {
    #[cfg_attr(flux, flux::variant(FieldDecision[0]))]
    NoChange,
    #[cfg_attr(flux, flux::variant(FieldDecision[1]))]
    Added,
    #[cfg_attr(flux, flux::variant(FieldDecision[2]))]
    Removed,
    #[cfg_attr(flux, flux::variant(FieldDecision[3]))]
    Changed,
    #[cfg_attr(flux, flux::variant(FieldDecision[4]))]
    Unknown,
}
#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn field_decision_spec(
        covered: bool,
        prior_present: bool,
        current_present: bool,
        has_delta: bool,
    ) -> FieldDecision {
        if !covered {
            FieldDecision::Unknown
        } else if prior_present && current_present && has_delta {
            FieldDecision::Changed
        } else if prior_present && !current_present {
            FieldDecision::Removed
        } else if !prior_present && current_present {
            FieldDecision::Added
        } else {
            FieldDecision::NoChange
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(covered: bool, prior_present: bool, current_present: bool, has_delta: bool) -> FieldDecision[if !covered { 4 } else if prior_present && current_present && has_delta { 3 } else if prior_present && !current_present { 2 } else if !prior_present && current_present { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == field_decision_spec(covered, prior_present, current_present, has_delta),
))]
pub(super) fn field_decision(
    covered: bool,
    prior_present: bool,
    current_present: bool,
    has_delta: bool,
) -> FieldDecision {
    if !covered {
        return FieldDecision::Unknown;
    }
    if prior_present && current_present && has_delta {
        return FieldDecision::Changed;
    }
    if prior_present && !current_present {
        return FieldDecision::Removed;
    }
    if !prior_present && current_present {
        return FieldDecision::Added;
    }
    FieldDecision::NoChange
}

#[cfg_attr(
    flux,
    flux::sig(fn(base: u32, head: u32, base_complete: bool, head_complete: bool) -> bool[base != 0 && head != 0 && base == head && base_complete && head_complete])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (base != 0u32 && head != 0u32 && base == head
            && base_complete && head_complete),
    )
)]
pub(super) fn required_field_admitted(
    base: u32,
    head: u32,
    base_complete: bool,
    head_complete: bool,
) -> bool {
    base != 0 && head != 0 && base == head && base_complete && head_complete
}

#[cfg_attr(
    flux,
    flux::sig(fn(comparable: bool, required_fields_complete: bool) -> bool[comparable && required_fields_complete])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (comparable && required_fields_complete),
    )
)]
pub(super) fn comparison_publication_admitted(
    comparable: bool,
    required_fields_complete: bool,
) -> bool {
    comparable && required_fields_complete
}
