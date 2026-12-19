#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "src/prices/p04/decision.rs"]
mod production_ec2_decision;

#[path = "src/prices/p03/decision/numeric.rs"]
mod production_tier_numeric;

#[cfg(inventory_verus)]
verus! {
    proof fn license_decision_matches_contract(has_license: bool, conflict: bool)
        ensures production_ec2_decision::license_set_admitted_spec(has_license, conflict)
            == (has_license && !conflict),
    {
        assert(production_ec2_decision::license_set_admitted_spec(has_license, conflict)
            == (has_license && !conflict));
    }

    proof fn selected_offer_requires_matching_platform_and_os(platform_match: bool, offer_match: bool)
        ensures production_ec2_decision::selected_os_rate_spec(platform_match, offer_match)
            == (platform_match && offer_match),
        platform_match && !offer_match
            ==> !production_ec2_decision::selected_os_rate_spec(platform_match, offer_match),
        !platform_match
            ==> !production_ec2_decision::selected_os_rate_spec(platform_match, offer_match),
    {
        assert(production_ec2_decision::selected_os_rate_spec(platform_match, offer_match)
            == (platform_match && offer_match));
    }

    proof fn candidate_selection_is_exact(dimensions: bool, family: bool, already_selected: bool)
        ensures production_ec2_decision::candidate_decision_spec(dimensions, family, already_selected)
            == if !dimensions {
                production_ec2_decision::CandidateDecision::Skip
            } else if !family {
                production_ec2_decision::CandidateDecision::FamilyMismatch
            } else if already_selected {
                production_ec2_decision::CandidateDecision::Ambiguous
            } else {
                production_ec2_decision::CandidateDecision::Select
            },
    {
        assert(production_ec2_decision::candidate_decision_spec(dimensions, family, already_selected)
            == if !dimensions {
                production_ec2_decision::CandidateDecision::Skip
            } else if !family {
                production_ec2_decision::CandidateDecision::FamilyMismatch
            } else if already_selected {
                production_ec2_decision::CandidateDecision::Ambiguous
            } else {
                production_ec2_decision::CandidateDecision::Select
            });
    }

    proof fn proof_price_contract_decisions() {
        license_decision_matches_contract(true, true);
        license_decision_matches_contract(true, false);
        selected_offer_requires_matching_platform_and_os(true, false);
        selected_offer_requires_matching_platform_and_os(false, true);
        candidate_selection_is_exact(true, true, false);
        candidate_selection_is_exact(true, false, false);
        candidate_selection_is_exact(true, true, true);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(family_matches: bool, already_selected: bool,
    platform_and_os_match: bool, offer_matches: bool, license_present: bool,
    license_conflict: bool, rate_units: i128{rate_units >= 0},
    quantity_units: i128{quantity_units >= 0}) -> Option<(i128, i128)>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (family_matches && !already_selected
        && platform_and_os_match && offer_matches
        && license_present && !license_conflict
        && production_tier_numeric::weighted_amount_fits(rate_units, quantity_units)),
    result is Some ==> result->Some_0.0 as int
        == (rate_units as int * quantity_units as int) / 10000000000,
    result is Some ==> result->Some_0.1 as int
        == (rate_units as int * quantity_units as int) % 10000000000,
))]
fn admitted_rate_charge(
    family_matches: bool,
    already_selected: bool,
    platform_and_os_match: bool,
    offer_matches: bool,
    license_present: bool,
    license_conflict: bool,
    rate_units: i128,
    quantity_units: i128,
) -> Option<(i128, i128)> {
    let candidate = production_ec2_decision::candidate_decision(
        true, family_matches, already_selected,
    );
    let candidate_admitted = match candidate {
        production_ec2_decision::CandidateDecision::Select => true,
        _ => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(candidate == production_ec2_decision::candidate_decision_spec(
            true, family_matches, already_selected));
        candidate_selection_is_exact(true, family_matches, already_selected);
        if !family_matches {
            assert(candidate == production_ec2_decision::CandidateDecision::FamilyMismatch);
        } else if already_selected {
            assert(candidate == production_ec2_decision::CandidateDecision::Ambiguous);
        } else {
            assert(candidate == production_ec2_decision::CandidateDecision::Select);
        }
        assert(candidate_admitted == (family_matches && !already_selected));
    }
    let platform_admitted =
        production_ec2_decision::selected_os_rate(platform_and_os_match, offer_matches);
    let license_admitted =
        production_ec2_decision::license_set_admitted(license_present, license_conflict);
    #[cfg(inventory_verus)]
    proof! {
        assert(platform_admitted == (platform_and_os_match && offer_matches));
        assert(license_admitted == (license_present && !license_conflict));
    }
    let decision_admitted = candidate_admitted && platform_admitted && license_admitted;
    #[cfg(inventory_verus)]
    let expected_admission = family_matches && !already_selected
        && platform_and_os_match && offer_matches
        && license_present && !license_conflict;
    #[cfg(inventory_verus)]
    proof! {
        assert(decision_admitted == expected_admission);
    }
    let weighted = production_tier_numeric::weighted_amount(rate_units, quantity_units);
    let result = if decision_admitted { weighted } else { None };
    #[cfg(inventory_verus)]
    proof! {
        assert((weighted is Some) == production_tier_numeric::weighted_amount_fits(
            rate_units, quantity_units));
        if decision_admitted {
            assert(result == weighted);
            assert((result is Some) == production_tier_numeric::weighted_amount_fits(
                rate_units, quantity_units));
            assert((result is Some) ==> (family_matches && !already_selected
                && platform_and_os_match && offer_matches
                && license_present && !license_conflict));
        } else {
            assert(result == None);
            assert(!(decision_admitted
                && production_tier_numeric::weighted_amount_fits(rate_units, quantity_units)));
            assert(!(result is Some));
        }
        assert((result is Some) == (family_matches && !already_selected
            && platform_and_os_match && offer_matches
            && license_present && !license_conflict
            && production_tier_numeric::weighted_amount_fits(rate_units, quantity_units)));
        assert((result is Some) ==> result->Some_0.0 as int
            == (rate_units as int * quantity_units as int) / 10000000000);
        assert((result is Some) ==> result->Some_0.1 as int
            == (rate_units as int * quantity_units as int) % 10000000000);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn production_ec2_arithmetic_bridge() -> bool {
    let linux_result = admitted_rate_charge(
        true, false, true, true, true, false, 1_000_000_000, 240_000_000_000,
    );
    let windows_result = admitted_rate_charge(
        true, false, true, true, true, false, 2_000_000_000, 240_000_000_000,
    );
    let rejected_os = admitted_rate_charge(
        true, false, true, false, true, false, 2_000_000_000, 240_000_000_000,
    );
    let rejected_license = admitted_rate_charge(
        true, false, true, true, true, true, 1_000_000_000, 240_000_000_000,
    );
    #[cfg(inventory_verus)]
    proof! {
        assert(linux_result == Some((24_000_000_000, 0))) by (compute);
        assert(windows_result == Some((48_000_000_000, 0))) by (compute);
        assert(rejected_os == None) by (compute);
        assert(rejected_license == None) by (compute);
    }
    let (linux_charge, windows_charge) = match (linux_result, windows_result) {
        (Some(linux), Some(windows)) => (linux, windows),
        _ => return false,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(linux_charge.0 == 24_000_000_000) by (compute);
        assert(linux_charge.1 == 0) by (compute);
        assert(windows_charge.0 == 48_000_000_000) by (compute);
        assert(windows_charge.1 == 0) by (compute);
    }
    let first_result = production_tier_numeric::tier_quantity(240_000_000_000, 0, true, 20_000_000_000);
    let second_result = production_tier_numeric::tier_quantity(240_000_000_000, 20_000_000_000, true, 100_000_000_000);
    let third_result = production_tier_numeric::tier_quantity(240_000_000_000, 100_000_000_000, false, 0);
    let (first, second, third) = match (first_result, second_result, third_result) {
        (Some(first), Some(second), Some(third)) => (first, second, third),
        _ => return false,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(first == 20_000_000_000) by (compute);
        assert(second == 80_000_000_000) by (compute);
        assert(third == 140_000_000_000) by (compute);
    }
    let exact_tier_result = production_tier_numeric::tier_quantity(20_000_000_000, 0, true, 20_000_000_000);
    let beyond_tier_result = production_tier_numeric::tier_quantity(20_000_000_001, 0, true, 20_000_000_000);
    let (exact_tier, beyond_tier) = match (exact_tier_result, beyond_tier_result) {
        (Some(exact), Some(beyond)) => (exact, beyond),
        _ => return false,
    };
    let maximum_units = production_tier_numeric::weighted_amount(i128::MAX, 10_000_000_000);
    let overflow_units = production_tier_numeric::weighted_amount(i128::MAX, 20_000_000_000);
    let first_charge_result = production_tier_numeric::weighted_amount(1_000_000_000, first);
    let second_charge_result = production_tier_numeric::weighted_amount(2_000_000_000, second);
    let third_charge_result = production_tier_numeric::weighted_amount(3_000_000_000, third);
    let (first_charge, second_charge, third_charge) =
        match (first_charge_result, second_charge_result, third_charge_result) {
            (Some(first), Some(second), Some(third)) => (first, second, third),
            _ => return false,
        };
    #[cfg(inventory_verus)]
    proof! {
        assert(first_charge.0 == 2_000_000_000) by (compute);
        assert(first_charge.1 == 0) by (compute);
        assert(second_charge.0 == 16_000_000_000) by (compute);
        assert(second_charge.1 == 0) by (compute);
        assert(third_charge.0 == 42_000_000_000) by (compute);
        assert(third_charge.1 == 0) by (compute);
    }
    let partial_result = production_tier_numeric::checked_total(first_charge.0, second_charge.0);
    let total_result = match partial_result {
        Some(partial) => production_tier_numeric::checked_total(partial, third_charge.0),
        None => return false,
    };
    let (partial, total) = match (partial_result, total_result) {
        (Some(partial), Some(total)) => (partial, total),
        _ => return false,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(partial == 18_000_000_000) by (compute);
        assert(total == 60_000_000_000) by (compute);
    }
    let boundary_ok = production_tier_numeric::tier_bounds_valid(0, true, 20_000_000_000);
    let invalid_boundary = production_tier_numeric::tier_bounds_valid(20_000_000_000, true, 20_000_000_000);
    #[cfg(inventory_verus)]
    proof! {
        assert(rejected_os.is_none() && rejected_license.is_none());
        assert(linux_charge != windows_charge);
        assert(exact_tier == beyond_tier);
        assert(production_tier_numeric::weighted_amount_fits(
            i128::MAX, 10_000_000_000)) by (compute);
        assert(maximum_units.is_some());
        assert(overflow_units.is_none());
        assert(boundary_ok && !invalid_boundary);
    }
    linux_charge == (24_000_000_000, 0)
        && windows_charge == (48_000_000_000, 0)
        && rejected_os.is_none()
        && rejected_license.is_none()
        && linux_charge != windows_charge
        && first == 20_000_000_000
        && second == 80_000_000_000
        && third == 140_000_000_000
        && exact_tier == 20_000_000_000
        && beyond_tier == 20_000_000_000
        && maximum_units.is_some()
        && overflow_units.is_none()
        && first_charge == (2_000_000_000, 0)
        && second_charge == (16_000_000_000, 0)
        && third_charge == (42_000_000_000, 0)
        && partial == 18_000_000_000
        && total == 60_000_000_000
        && boundary_ok
        && !invalid_boundary
}

#[cfg(not(inventory_verus))]
fn main() -> std::process::ExitCode {
    let decisions_hold = production_ec2_decision::hour_unit_admitted(true)
        && !production_ec2_decision::hour_unit_admitted(false)
        && production_ec2_decision::license_set_admitted(true, false)
        && !production_ec2_decision::license_set_admitted(true, true)
        && !production_ec2_decision::license_set_admitted(false, false)
        && production_ec2_decision::selected_os_rate(true, true)
        && !production_ec2_decision::selected_os_rate(true, false)
        && production_ec2_decision::candidate_decision(true, true, false)
            == production_ec2_decision::CandidateDecision::Select
        && production_ec2_decision::candidate_decision(true, false, false)
            == production_ec2_decision::CandidateDecision::FamilyMismatch
        && production_ec2_decision::candidate_decision(true, true, true)
            == production_ec2_decision::CandidateDecision::Ambiguous;
    if decisions_hold && production_ec2_arithmetic_bridge() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
