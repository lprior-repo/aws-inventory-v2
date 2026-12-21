#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wlambda05.rs"]
mod wlambda05;

use vstd::prelude::*;
use wlambda05::{
    AliasState, Architecture, CheckId, Classification, FunctionEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason,
};

verus! {

pub open spec fn policy() -> LambdaPolicy {
    LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 }
}

pub open spec fn rates() -> LambdaRates {
    LambdaRates { x86_rate_per_gb_second: Some(3), arm_rate_per_gb_second: Some(2) }
}

pub open spec fn arch_example() -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::X86_64,
        duration_gb_seconds: Some(200),
        requests: Some(100_000),
        arch_share_scaled: Some(10_000),
        alias_state: AliasState::Unobserved,
        alias_age_days: None,
    }
}

pub open spec fn expired_test_alias() -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::Arm64,
        duration_gb_seconds: None,
        requests: None,
        arch_share_scaled: None,
        alias_state: AliasState::ExpiredTest,
        alias_age_days: Some(45),
    }
}

pub open spec fn missing_arch_observation() -> FunctionEvidence {
    FunctionEvidence { duration_gb_seconds: None, ..arch_example() }
}

pub open spec fn active_alias() -> FunctionEvidence {
    FunctionEvidence {
        alias_state: AliasState::Active,
        alias_age_days: Some(45),
        ..expired_test_alias()
    }
}

/// The deployed x86_64 example prices only the architecture-delta ID, at
/// 200 monthly USD micros, using the executable classification specification.
proof fn architecture_price_delta_isolated()
    ensures
        (wlambda05::classify_spec(CheckId::ArchPriceDelta, arch_example(), policy(), rates()) == (
        Classification::Priced { monthly_savings: 200 })),
{
    assert(wlambda05::classify_arch_spec(arch_example(), policy(), rates()) == (
    Classification::Priced { monthly_savings: 200 }));
}

/// An expired alias past retention is a hygiene finding only and never priced.
proof fn expired_test_alias_is_unpriced()
    ensures
        wlambda05::classify_spec(CheckId::ExpiredTestAlias, expired_test_alias(), policy(), rates())
            == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_alias_spec(expired_test_alias(), policy()) == (
    Classification::BelowThreshold { monthly_cost: 0 }));
}

/// The alias check ignores irrelevant architecture billing fields, matching
/// executable alias classification even when duration is malformed.
proof fn alias_ignores_invalid_architecture_quantity()
    ensures
        wlambda05::classify_spec(
            CheckId::ExpiredTestAlias,
            FunctionEvidence { duration_gb_seconds: Some(-1), ..expired_test_alias() },
            policy(),
            rates(),
        ) == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence { duration_gb_seconds: Some(-1), ..expired_test_alias() },
        policy(),
    ) == (Classification::BelowThreshold { monthly_cost: 0 }));
}

/// Removing the duration observation makes the architecture check unknown.
proof fn missing_arch_observation_has_no_savings()
    ensures
        wlambda05::classify_spec(
            CheckId::ArchPriceDelta,
            missing_arch_observation(),
            policy(),
            rates(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingDuration),
{
    assert(wlambda05::classify_arch_spec(missing_arch_observation(), policy(), rates())
        == Classification::NotAssessed(NotAssessedReason::MissingDuration));
}

/// Intermediate multiplication overflow is rejected just like the checked
/// executable classification, even when a later equal-rate delta is zero.
proof fn intermediate_overflow_is_not_assessed()
    ensures
        wlambda05::classify_spec(
            CheckId::ArchPriceDelta,
            FunctionEvidence {
                duration_gb_seconds: Some(i128::MAX),
                arch_share_scaled: Some(2),
                ..arch_example()
            },
            policy(),
            LambdaRates { x86_rate_per_gb_second: Some(2), arm_rate_per_gb_second: Some(2) },
        ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    assert(wlambda05::checked_i128_product_spec(i128::MAX, 2) == None);
    assert(wlambda05::classify_arch_spec(
        FunctionEvidence {
            duration_gb_seconds: Some(i128::MAX),
            arch_share_scaled: Some(2),
            ..arch_example()
        },
        policy(),
        LambdaRates { x86_rate_per_gb_second: Some(2), arm_rate_per_gb_second: Some(2) },
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// A resolved equal rate is a known zero delta, not a savings claim.
proof fn known_zero_delta_is_not_priced()
    ensures
        wlambda05::classify_spec(
            CheckId::ArchPriceDelta,
            arch_example(),
            policy(),
            LambdaRates { x86_rate_per_gb_second: Some(2), arm_rate_per_gb_second: Some(2) },
        ) == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_arch_spec(
        arch_example(),
        policy(),
        LambdaRates { x86_rate_per_gb_second: Some(2), arm_rate_per_gb_second: Some(2) },
    ) == (Classification::BelowThreshold { monthly_cost: 0 }));
}

/// An active alias is an adverse counterexample, not an expired-test match.
proof fn active_alias_does_not_match()
    ensures
        wlambda05::classify_spec(CheckId::ExpiredTestAlias, active_alias(), policy(), rates())
            == Classification::NotEligible,
{
    assert(wlambda05::classify_alias_spec(active_alias(), policy()) == Classification::NotEligible);
}

/// The alias age threshold rejects an expired alias despite retention elapsed,
/// then admits it exactly at the configured boundary.
proof fn alias_threshold_blocks_near_boundary()
    ensures
        wlambda05::classify_spec(
            CheckId::ExpiredTestAlias,
            FunctionEvidence { alias_age_days: Some(44), ..expired_test_alias() },
            LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 },
            rates(),
        ) == Classification::NotEligible,
        wlambda05::classify_spec(
            CheckId::ExpiredTestAlias,
            FunctionEvidence { alias_age_days: Some(45), ..expired_test_alias() },
            LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 },
            rates(),
        ) == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence { alias_age_days: Some(44), ..expired_test_alias() },
        LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 },
    ) == Classification::NotEligible);
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence { alias_age_days: Some(45), ..expired_test_alias() },
        LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 },
    ) == (Classification::BelowThreshold { monthly_cost: 0 }));
}

/// A live expired alias within retention is not eligible for cleanup guidance.
proof fn retention_blocks_alias_guidance()
    ensures
        wlambda05::classify_spec(
            CheckId::ExpiredTestAlias,
            FunctionEvidence { alias_age_days: Some(29), ..expired_test_alias() },
            policy(),
            rates(),
        ) == Classification::NotEligible,
{
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence { alias_age_days: Some(29), ..expired_test_alias() },
        policy(),
    ) == Classification::NotEligible);
}

/// All positive savings are exact threshold decisions; nonpositive savings do
/// not become claims even when configured threshold is zero or negative.
proof fn exact_threshold_decision(cost: i128, threshold: i128)
    ensures
        wlambda05::either_side(cost, threshold),
{
    assert(wlambda05::either_side(cost, threshold));
}

} // verus!
