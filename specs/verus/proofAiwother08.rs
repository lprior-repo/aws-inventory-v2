#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother08.rs"]
mod wother08;

use vstd::prelude::*;
use wother08::*;

verus! {

fn witness_quote_helpers() {
    let month_boundary = wother08::monthly_interval_bounds_valid(
        2026u32,
        11u32,
        1u32,
        0u32,
        2026u32,
        12u32,
        1u32,
        0u32,
    );
    assert(month_boundary);
    let invalid_month = wother08::monthly_interval_bounds_valid(
        2026u32,
        11u32,
        2u32,
        0u32,
        2026u32,
        12u32,
        1u32,
        0u32,
    );
    assert(!invalid_month);
    let interval_end_equal = wother08::monthly_interval_end_not_after_assessment(
        20_789i128,
        0i128,
        20_789i128,
        0i128,
    );
    assert(interval_end_equal);
    let assessment_day: i128 = 20_789;
    let future_day: i128 = 20_790;
    let interval_end_future = wother08::monthly_interval_end_not_after_assessment(
        future_day,
        0i128,
        assessment_day,
        0i128,
    );
    assert(!interval_end_future);
    let converted = wother08::price_amount_to_monthly_cents(250_000_000_000i128);
    assert(converted == Ok::<i128, NotAssessedReason>(2500i128));
    let negative = wother08::price_amount_to_monthly_cents(-1i128);
    assert(negative == Err::<i128, NotAssessedReason>(NotAssessedReason::InvalidQuote));
    let fractional = wother08::price_amount_to_monthly_cents(1i128);
    assert(fractional == Err::<i128, NotAssessedReason>(NotAssessedReason::FractionalCentQuote));
    let cleanup_policy = wother08::policy_cleanup();
    assert(cleanup_policy == policy_cleanup_spec());
    let retained_policy = wother08::policy_retained();
    assert(retained_policy == policy_retained_spec());
}

fn witness_cleanup_priced() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let result = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(result == Classification::Priced { monthly_savings: 2500i128 });
    let actual_retained = wother08::classify(
        CheckId::SandboxStackExpiredRetained,
        ev,
        wother08::policy_retained(),
    );
    assert(actual_retained == Classification::NotEligible);
}

fn witness_retained() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(true),
        monthly_cost_cents: Some(2500i128),
    };
    let actual_retained = wother08::classify(
        CheckId::SandboxStackExpiredRetained,
        ev,
        wother08::policy_retained(),
    );
    assert(actual_retained == Classification::Retained);
    let actual_cleanup = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual_cleanup == Classification::NotEligible);
}

fn witness_unpriced_reason() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: None,
    };
    let actual = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual == Classification::Unpriced(NotAssessedReason::MissingCost));
}

fn witness_missing_status_not_assessed() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: None,
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual == Classification::NotAssessed(NotAssessedReason::MissingStatus));
}

fn witness_missing_last_update_not_assessed() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: None,
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual == Classification::NotAssessed(NotAssessedReason::MissingLastUpdate));
}

fn witness_active_stack_not_eligible() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::InProgress),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual == Classification::NotEligible);
}

fn witness_production_not_eligible() {
    let ev = StackEvidence {
        environment: Some(Environment::Production),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual == Classification::NotEligible);
}

fn witness_lookback_boundary() {
    let ev89 = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(89i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual_below_lookback = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev89,
        wother08::policy_cleanup(),
    );
    assert(actual_below_lookback == Classification::NotEligible);
    let ev90 = StackEvidence { age_days: Some(90i128), ..ev89 };
    let actual_at_lookback = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev90,
        wother08::policy_cleanup(),
    );
    assert(actual_at_lookback == Classification::Priced { monthly_savings: 2500i128 });
}

fn witness_threshold_boundary() {
    let actual_equal_threshold = wother08::threshold_classification(1000i128, 1000i128);
    assert(actual_equal_threshold == Classification::Priced { monthly_savings: 1000i128 });
    let actual_below_threshold = wother08::threshold_classification(999i128, 1000i128);
    assert(actual_below_threshold == Classification::BelowThreshold { monthly_cost: 999i128 });
    let actual_above_threshold = wother08::threshold_classification(1001i128, 1000i128);
    assert(actual_above_threshold == Classification::Priced { monthly_savings: 1001i128 });
}

proof fn witness_threshold_either_side_symbolic() {
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

fn witness_missing_environment_not_assessed() {
    let ev = StackEvidence {
        environment: None,
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual_cleanup = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual_cleanup == Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag));
    let actual_retained = wother08::classify(
        CheckId::SandboxStackExpiredRetained,
        ev,
        wother08::policy_retained(),
    );
    assert(actual_retained == Classification::NotAssessed(
        NotAssessedReason::MissingEnvironmentTag,
    ));
}

fn witness_negative_values_invalid() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(-1i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500i128),
    };
    let actual_invalid_age = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual_invalid_age == Classification::NotAssessed(NotAssessedReason::InvalidAge));
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120i128),
        retention_protected: Some(false),
        monthly_cost_cents: Some(-500i128),
    };
    let actual_invalid_cost = wother08::classify(
        CheckId::SandboxStackExpiredCleanup,
        ev,
        wother08::policy_cleanup(),
    );
    assert(actual_invalid_cost == Classification::NotAssessed(NotAssessedReason::InvalidCost));
}

fn witness_zero_cost_zero_threshold() {
    let zero_result = wother08::threshold_classification(0i128, 0i128);
    assert(zero_result == Classification::BelowThreshold { monthly_cost: 0i128 });
    let negative_result = wother08::threshold_classification(-5i128, -10i128);
    assert(negative_result == Classification::BelowThreshold { monthly_cost: -5i128 });
}

fn main() {
}

}
