#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wec205/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

use decision::{Check, Exclusion, Input, Kind, Outcome, Reason};

exec fn reservation_input(scope_complete: bool) -> (result: Input)
    ensures
        result.check == Check::Reservation,
        result.kind == Kind::Reservation,
        result.lookback_days == Some(30),
        result.dependency_scope_complete == scope_complete,
        result.reserved_units == Some(4),
        result.peak_used_units == Some(0),
        result.threshold_units == 1,
        result.required_lookback_days == 14,
{
    Input {
        check: Check::Reservation,
        kind: Kind::Reservation,
        lookback_days: Some(30),
        dependency_scope_complete: scope_complete,
        reserved_units: Some(4),
        peak_used_units: Some(0),
        min_size: None,
        peak_in_service: None,
        exclusion: None,
        threshold_units: 1,
        required_lookback_days: 14,
    }
}

exec fn asg_input(min_size: i128, peak_in_service: i128, scope_complete: bool) -> (result: Input)
    ensures
        result.check == Check::Asg,
        result.kind == Kind::Asg,
        result.lookback_days == Some(30),
        result.dependency_scope_complete == scope_complete,
        result.min_size == Some(min_size),
        result.peak_in_service == Some(peak_in_service),
        result.threshold_units == 1,
        result.required_lookback_days == 14,
{
    Input {
        check: Check::Asg,
        kind: Kind::Asg,
        lookback_days: Some(30),
        dependency_scope_complete: scope_complete,
        reserved_units: None,
        peak_used_units: None,
        min_size: Some(min_size),
        peak_in_service: Some(peak_in_service),
        exclusion: None,
        threshold_units: 1,
        required_lookback_days: 14,
    }
}

/// Production-core result has only unit evidence; it cannot claim currency or savings.
fn unused_reservation_has_no_price_component() {
    let result = decision::classify(reservation_input(true));
    assert(result == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
}

/// The same production core rejects invalid scope and only returns to unit evidence
/// after complete scope returns; no quote or priced outcome is invented.
fn reservation_scope_recovery_remains_unpriced() {
    let rejected = decision::classify(reservation_input(false));
    assert(rejected == Outcome::NotAssessed(Reason::IncompleteDependencyScope));
    let recovered = decision::classify(reservation_input(true));
    assert(recovered == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
}

fn asg_excess_is_unit_evidence_only() {
    let result = decision::classify(asg_input(6, 2, true));
    assert(result == Outcome::AsgExcess {
        min_size: 6,
        peak_in_service: 2,
        lookback_days: 30,
        excess_units: 4,
    });
}

/// ASG scope rejection and recovery are tied to the production classifier; the
/// recovered result carries unit evidence only and has no priced outcome variant.
fn asg_scope_recovery_remains_unpriced() {
    let rejected = decision::classify(asg_input(6, 2, false));
    assert(rejected == Outcome::NotAssessed(Reason::IncompleteDependencyScope));
    let recovered = decision::classify(asg_input(6, 2, true));
    assert(recovered == Outcome::AsgExcess {
        min_size: 6,
        peak_in_service: 2,
        lookback_days: 30,
        excess_units: 4,
    });
}

/// Both production decisions return unit evidence rather than a priced outcome.
fn both_qualifying_decisions_are_unpriced_unit_only() {
    let reservation = decision::classify(reservation_input(true));
    let asg = decision::classify(asg_input(6, 2, true));
    assert(reservation == Outcome::ReservationExcess {
        reserved_units: 4, peak_used_units: 0, lookback_days: 30, excess_units: 4,
    });
    assert(asg == Outcome::AsgExcess {
        min_size: 6, peak_in_service: 2, lookback_days: 30, excess_units: 4,
    });
}

fn active_reservation_counterexample_never_matches() {
    let input = Input {
        peak_used_units: Some(1),
        ..reservation_input(true)
    };
    assert(decision::classify(input) == Outcome::NoMatch);
}

fn active_asg_counterexamples_never_match() {
    assert(decision::classify(asg_input(2, 2, true)) == Outcome::NoMatch);
    assert(decision::classify(asg_input(2, 3, true)) == Outcome::NoMatch);
}

fn exclusions_remain_excluded_before_pricing() {
    let input = Input {
        exclusion: Some(Exclusion::Protection),
        ..reservation_input(true)
    };
    assert(decision::classify(input) == Outcome::Excluded(Exclusion::Protection));
}

} // verus!
