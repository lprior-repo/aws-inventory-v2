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

exec fn lambda_policy() -> (result: LambdaPolicy)
    ensures
        result.arch_threshold == 100,
        result.alias_threshold == 45,
        result.retention_days == 30,
{
    LambdaPolicy { arch_threshold: 100, alias_threshold: 45, retention_days: 30 }
}

exec fn lambda_arch_example() -> (result: FunctionEvidence)
    ensures
        result.architecture == Architecture::X86_64,
        result.duration_gb_seconds == Some(200),
        result.requests == Some(100_000),
        result.arch_share_scaled == Some(10_000),
        result.alias_state == AliasState::Unobserved,
        result.alias_age_days == None,
{
    FunctionEvidence {
        architecture: Architecture::X86_64,
        duration_gb_seconds: Some(200),
        requests: Some(100_000),
        arch_share_scaled: Some(10_000),
        alias_state: AliasState::Unobserved,
        alias_age_days: None,
    }
}

exec fn lambda_expired_alias() -> (result: FunctionEvidence)
    ensures
        result.architecture == Architecture::Arm64,
        result.duration_gb_seconds == None,
        result.requests == None,
        result.arch_share_scaled == None,
        result.alias_state == AliasState::ExpiredTest,
        result.alias_age_days == Some(45),
{
    FunctionEvidence {
        architecture: Architecture::Arm64,
        duration_gb_seconds: None,
        requests: None,
        arch_share_scaled: None,
        alias_state: AliasState::ExpiredTest,
        alias_age_days: Some(45),
    }
}

exec fn lambda_missing_arch() -> (result: FunctionEvidence)
    ensures
        result.architecture == Architecture::X86_64,
        result.duration_gb_seconds == None,
        result.requests == Some(100_000),
        result.arch_share_scaled == Some(10_000),
        result.alias_state == AliasState::Unobserved,
        result.alias_age_days == None,
{
    FunctionEvidence {
        architecture: Architecture::X86_64,
        duration_gb_seconds: None,
        requests: Some(100_000),
        arch_share_scaled: Some(10_000),
        alias_state: AliasState::Unobserved,
        alias_age_days: None,
    }
}

exec fn architecture_price_delta_without_rates_is_unpriced() -> (result: Classification)
    ensures
        result == wlambda05::classify_without_rates_spec(
            CheckId::ArchPriceDelta,
            arch_example(),
            policy(),
        ),
{
    let result = wlambda05::classify(
        CheckId::ArchPriceDelta,
        lambda_arch_example(),
        lambda_policy(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    result
}

exec fn expired_test_alias_is_unpriced() -> (result: Classification)
    ensures
        result == wlambda05::classify_without_rates_spec(
            CheckId::ExpiredTestAlias,
            expired_test_alias(),
            policy(),
        ),
{
    let result = wlambda05::classify(
        CheckId::ExpiredTestAlias,
        lambda_expired_alias(),
        lambda_policy(),
    );
    assert(result == Classification::BelowThreshold { monthly_cost: 0 });
    result
}

proof fn alias_ignores_invalid_architecture_quantity()
    ensures
        wlambda05::classify_spec(
            CheckId::ExpiredTestAlias,
            FunctionEvidence { duration_gb_seconds: Some(-1i128), ..expired_test_alias() },
            policy(),
            rates(),
        ) == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence { duration_gb_seconds: Some(-1i128), ..expired_test_alias() },
        policy(),
    ) == (Classification::BelowThreshold { monthly_cost: 0 }));
}

exec fn missing_arch_observation_has_no_savings() -> (result: Classification)
    ensures
        result == wlambda05::classify_without_rates_spec(
            CheckId::ArchPriceDelta,
            missing_arch_observation(),
            policy(),
        ),
{
    let result = wlambda05::classify(
        CheckId::ArchPriceDelta,
        lambda_missing_arch(),
        lambda_policy(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDuration));
    result
}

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

exec fn missing_rate_is_unpriced() -> (result: Classification)
    ensures
        result == wlambda05::classify_without_rates_spec(
            CheckId::ArchPriceDelta,
            arch_example(),
            policy(),
        ),
{
    let result = wlambda05::classify(
        CheckId::ArchPriceDelta,
        lambda_arch_example(),
        lambda_policy(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    result
}

exec fn active_alias_does_not_match() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let result = wlambda05::classify(
        CheckId::ExpiredTestAlias,
        FunctionEvidence {
            architecture: Architecture::Arm64,
            duration_gb_seconds: None,
            requests: None,
            arch_share_scaled: None,
            alias_state: AliasState::Active,
            alias_age_days: Some(45),
        },
        lambda_policy(),
    );
    assert(result == Classification::NotEligible);
    result
}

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

proof fn exact_threshold_decision(cost: i128, threshold: i128)
    ensures
        wlambda05::either_side(cost, threshold),
{
    assert(wlambda05::either_side(cost, threshold));
}

} // verus!
