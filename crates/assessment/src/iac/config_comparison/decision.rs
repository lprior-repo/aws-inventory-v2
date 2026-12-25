#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonStatus {
    #[cfg_attr(flux, flux::variant(ComparisonStatus[0]))]
    Match,
    #[cfg_attr(flux, flux::variant(ComparisonStatus[1]))]
    Mismatch,
    #[cfg_attr(flux, flux::variant(ComparisonStatus[2]))]
    Unknown,
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn decide_spec(
    declared_known: bool,
    observed_present: bool,
    type_compatible: bool,
    equal: bool,
    sensitive: bool,
) -> ComparisonStatus {
    if sensitive || !declared_known || !observed_present || !type_compatible {
        ComparisonStatus::Unknown
    } else if equal {
        ComparisonStatus::Match
    } else {
        ComparisonStatus::Mismatch
    }
}

pub open spec fn decide_numeric_spec(comparison: Option<bool>) -> ComparisonStatus {
    match comparison {
        Some(true) => ComparisonStatus::Match,
        Some(false) => ComparisonStatus::Mismatch,
        None => ComparisonStatus::Unknown,
    }
}
}

#[cfg_attr(flux, flux::sig(fn(
    declared_known: bool,
    observed_present: bool,
    type_compatible: bool,
    equal: bool,
    sensitive: bool,
) -> ComparisonStatus[
    if sensitive || !declared_known || !observed_present || !type_compatible { 2 }
    else if equal { 0 }
    else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decide_spec(declared_known, observed_present, type_compatible, equal, sensitive),
))]
pub fn decide(
    declared_known: bool,
    observed_present: bool,
    type_compatible: bool,
    equal: bool,
    sensitive: bool,
) -> ComparisonStatus {
    if sensitive || !declared_known || !observed_present || !type_compatible {
        ComparisonStatus::Unknown
    } else if equal {
        ComparisonStatus::Match
    } else {
        ComparisonStatus::Mismatch
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decide_numeric_spec(comparison),
))]
pub fn decide_numeric(comparison: Option<bool>) -> ComparisonStatus {
    match comparison {
        Some(true) => ComparisonStatus::Match,
        Some(false) => ComparisonStatus::Mismatch,
        None => ComparisonStatus::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if sensitive || declared.is_none() || observed.is_none() {
        ComparisonStatus::Unknown
    } else if declared == observed {
        ComparisonStatus::Match
    } else {
        ComparisonStatus::Mismatch
    },
))]
pub fn decide_boolean(
    declared: Option<bool>,
    observed: Option<bool>,
    sensitive: bool,
) -> ComparisonStatus {
    if sensitive || declared.is_none() || observed.is_none() {
        ComparisonStatus::Unknown
    } else if declared == observed {
        ComparisonStatus::Match
    } else {
        ComparisonStatus::Mismatch
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (references_complete && scope_complete),
))]
pub fn indexed_evidence_admitted(references_complete: bool, scope_complete: bool) -> bool {
    references_complete && scope_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (declaration_matches && observation_matches),
))]
pub fn declaration_endpoint_admitted(declaration_matches: bool, observation_matches: bool) -> bool {
    declaration_matches && observation_matches
}
