#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify, *};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CandidateDecision {
    #[cfg_attr(flux, flux::variant(CandidateDecision[0]))]
    Skip,
    #[cfg_attr(flux, flux::variant(CandidateDecision[1]))]
    FamilyMismatch,
    #[cfg_attr(flux, flux::variant(CandidateDecision[2]))]
    Select,
    #[cfg_attr(flux, flux::variant(CandidateDecision[3]))]
    Ambiguous,
}

#[cfg_attr(flux, flux::sig(fn(is_hours: bool) -> bool[is_hours]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == hour_unit_admitted_spec(is_hours),
))]
pub fn hour_unit_admitted(is_hours: bool) -> bool {
    is_hours
}

#[cfg_attr(flux, flux::sig(fn(platform_and_os_match: bool, selected_offer_matches: bool) -> bool[platform_and_os_match && selected_offer_matches]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(selected => ensures
    selected == selected_os_rate_spec(platform_and_os_match, selected_offer_matches),
))]
pub fn selected_os_rate(
    platform_and_os_match: bool,
    selected_offer_matches: bool,
) -> bool {
    platform_and_os_match && selected_offer_matches
}

#[cfg_attr(flux, flux::sig(fn(has_license: bool, has_conflicting_license: bool) -> bool[has_license && !has_conflicting_license]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == license_set_admitted_spec(has_license, has_conflicting_license),
))]
pub fn license_set_admitted(has_license: bool, has_conflicting_license: bool) -> bool {
    has_license && !has_conflicting_license
}

#[cfg_attr(flux, flux::sig(fn(dimensions_match: bool, family_match: bool, selected: bool) -> CandidateDecision[
    if !dimensions_match { 0 } else if !family_match { 1 } else if selected { 3 } else { 2 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    decision == candidate_decision_spec(dimensions_match, family_match, selected),
))]
pub fn candidate_decision(
    dimensions_match: bool,
    family_match: bool,
    selected: bool,
) -> CandidateDecision {
    if !dimensions_match {
        CandidateDecision::Skip
    } else if !family_match {
        CandidateDecision::FamilyMismatch
    } else if selected {
        CandidateDecision::Ambiguous
    } else {
        CandidateDecision::Select
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn hour_unit_admitted_spec(is_hours: bool) -> bool {
        is_hours
    }

    pub open spec fn selected_os_rate_spec(
        platform_and_os_match: bool,
        selected_offer_matches: bool,
    ) -> bool {
        platform_and_os_match && selected_offer_matches
    }

    pub open spec fn license_set_admitted_spec(
        has_license: bool,
        has_conflicting_license: bool,
    ) -> bool {
        has_license && !has_conflicting_license
    }

    pub open spec fn candidate_decision_spec(
        dimensions_match: bool,
        family_match: bool,
        selected: bool,
    ) -> CandidateDecision {
        if !dimensions_match {
            CandidateDecision::Skip
        } else if !family_match {
            CandidateDecision::FamilyMismatch
        } else if selected {
            CandidateDecision::Ambiguous
        } else {
            CandidateDecision::Select
        }
    }
}

