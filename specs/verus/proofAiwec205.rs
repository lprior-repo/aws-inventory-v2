#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wec205/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

use decision::{Check, Exclusion, Input, Kind, Outcome, Reason, REQUIRED_LOOKBACK_DAYS};

exec fn reservation_input(scope_complete: bool) -> (result: Input)
    ensures
        result.check == Check::Reservation,
        result.kind == Kind::Reservation,
        result.lookback_days == Some(30i128),
        result.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE),
        result.usage_coverage == Some(decision::COMPLETE_30_DAY_COVERAGE),
        result.dependency_scope_complete == scope_complete,
        result.reserved_units == Some(4),
        result.peak_used_units == Some(0),
        result.min_size == None,
        result.peak_scheduled_demand == None,
        result.exclusion == None,
        result.threshold_units == 1,
{
    Input {
        check: Check::Reservation,
        kind: Kind::Reservation,
        lookback_days: Some(30i128),
        covered_days: Some(decision::COMPLETE_30_DAY_COVERAGE),
        usage_coverage: Some(decision::COMPLETE_30_DAY_COVERAGE),
        schedule_coverage: None,
        dependency_scope_complete: scope_complete,
        reserved_units: Some(4),
        peak_used_units: Some(0),
        min_size: None,
        peak_scheduled_demand: None,
        health_policy_complete: false,
        failover_reserve: None,
        exclusion: None,
        threshold_units: 1,
    }
}

exec fn asg_input(min_size: i128, peak_scheduled_demand: i128, scope_complete: bool) -> (result: Input)
    ensures
        result.check == Check::Asg,
        result.kind == Kind::Asg,
        result.lookback_days == Some(30i128),
        result.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE),
        result.schedule_coverage == Some(decision::COMPLETE_30_DAY_COVERAGE),
        result.health_policy_complete,
        result.failover_reserve == Some(false),
        result.dependency_scope_complete == scope_complete,
        result.min_size == Some(min_size),
        result.peak_scheduled_demand == Some(peak_scheduled_demand),
        result.reserved_units == None,
        result.peak_used_units == None,
        result.exclusion == None,
        result.threshold_units == 1,
{
    Input {
        check: Check::Asg,
        kind: Kind::Asg,
        lookback_days: Some(30i128),
        covered_days: Some(decision::COMPLETE_30_DAY_COVERAGE),
        usage_coverage: None,
        schedule_coverage: Some(decision::COMPLETE_30_DAY_COVERAGE),
        dependency_scope_complete: scope_complete,
        reserved_units: None,
        peak_used_units: None,
        min_size: Some(min_size),
        peak_scheduled_demand: Some(peak_scheduled_demand),
        health_policy_complete: true,
        failover_reserve: Some(false),
        exclusion: None,
        threshold_units: 1,
    }
}

exec fn unused_reservation_has_no_price_component() {
    let input = reservation_input(true);
    assert(input.check == Check::Reservation);
    assert(input.kind == Kind::Reservation);
    assert(input.lookback_days == Some(30i128));
    assert(input.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE));
    assert(input.dependency_scope_complete == true);
    assert(input.reserved_units == Some(4));
    assert(input.threshold_units == 1);
    assert(REQUIRED_LOOKBACK_DAYS == 30);
    assert(input.peak_used_units == Some(0));
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
}

exec fn reservation_scope_recovery_remains_unpriced() {
    let rejected_input = reservation_input(false);
    assert(rejected_input.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE));
    assert(rejected_input.dependency_scope_complete == false);
    let rejected_result = decision::classify(rejected_input);
    assert(rejected_result == decision::classify_spec(rejected_input));
    assert(rejected_result == Outcome::NotAssessed(Reason::IncompleteDependencyScope));
    let recovered_input = reservation_input(true);
    assert(recovered_input.dependency_scope_complete == true);
    let recovered_result = decision::classify(recovered_input);
    assert(recovered_result == decision::classify_spec(recovered_input));
    assert(recovered_result == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
}

exec fn asg_excess_is_unit_evidence_only() {
    let input = asg_input(6, 2, true);
    assert(input.check == Check::Asg);
    assert(input.kind == Kind::Asg);
    assert(input.lookback_days == Some(30i128));
    assert(input.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE));
    assert(input.dependency_scope_complete == true);
    assert(input.min_size == Some(6));
    assert(input.threshold_units == 1);
    assert(REQUIRED_LOOKBACK_DAYS == 30);
    assert(input.peak_scheduled_demand == Some(2));
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::AsgExcess {
        min_size: 6,
        peak_scheduled_demand: 2,
        lookback_days: 30,
        excess_units: 4,
    });
}

exec fn asg_scope_recovery_remains_unpriced() {
    let rejected_input = asg_input(6, 2, false);
    assert(rejected_input.covered_days == Some(decision::COMPLETE_30_DAY_COVERAGE));
    assert(rejected_input.dependency_scope_complete == false);
    let rejected_result = decision::classify(rejected_input);
    assert(rejected_result == decision::classify_spec(rejected_input));
    assert(rejected_result == Outcome::NotAssessed(Reason::IncompleteDependencyScope));
    let recovered_input = asg_input(6, 2, true);
    assert(recovered_input.dependency_scope_complete == true);
    let recovered_result = decision::classify(recovered_input);
    assert(recovered_result == decision::classify_spec(recovered_input));
    assert(recovered_result == Outcome::AsgExcess {
        min_size: 6,
        peak_scheduled_demand: 2,
        lookback_days: 30,
        excess_units: 4,
    });
}

exec fn independent_reservation_classifications_remain_unit_only() {
    let first_input = reservation_input(true);
    let first = decision::classify(first_input);
    assert(first == decision::classify_spec(first_input));
    let second_input = reservation_input(true);
    let second_result = decision::classify(second_input);
    assert(second_result == decision::classify_spec(second_input));
    assert(first == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
    assert(second_result == first);
}

exec fn both_qualifying_decisions_are_unpriced_unit_only() {
    let reservation_case = reservation_input(true);
    let reservation_result = decision::classify(reservation_case);
    assert(reservation_result == decision::classify_spec(reservation_case));
    let asg_case = asg_input(6, 2, true);
    let asg_result = decision::classify(asg_case);
    assert(asg_result == decision::classify_spec(asg_case));
    assert(reservation_result == Outcome::ReservationExcess {
        reserved_units: 4,
        peak_used_units: 0,
        lookback_days: 30,
        excess_units: 4,
    });
    assert(asg_result == Outcome::AsgExcess {
        min_size: 6,
        peak_scheduled_demand: 2,
        lookback_days: 30,
        excess_units: 4,
    });
}

exec fn scheduled_demand_three_is_a_near_miss() {
    let input = asg_input(4, 3, true);
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::NoMatch);
}

exec fn active_reservation_counterexample_never_matches() {
    let base_input = reservation_input(true);
    let input = Input { peak_used_units: Some(1), ..base_input };
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::NoMatch);
}

exec fn nonzero_reservation_use_never_matches_at_zero_threshold() {
    let base_input = reservation_input(true);
    let input = Input { peak_used_units: Some(1), threshold_units: 0, ..base_input };
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::NoMatch);
}

exec fn active_asg_counterexamples_never_match() {
    let equal_input = asg_input(2, 2, true);
    let equal_result = decision::classify(equal_input);
    assert(equal_result == decision::classify_spec(equal_input));
    assert(equal_result == Outcome::NoMatch);

    let above_input = asg_input(2, 3, true);
    let above_result = decision::classify(above_input);
    assert(above_result == decision::classify_spec(above_input));
    assert(above_result == Outcome::NoMatch);
}

exec fn exclusions_remain_excluded_before_pricing() {
    let base_input = reservation_input(true);
    let input = Input { exclusion: Some(Exclusion::Protection), ..base_input };
    let result = decision::classify(input);
    assert(result == decision::classify_spec(input));
    assert(result == Outcome::Excluded(Exclusion::Protection));
}

}
