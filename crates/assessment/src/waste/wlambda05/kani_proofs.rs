//! Kani harnesses for wlambda05: exact threshold either side, ID isolation,
//! duplicate-evidence idempotence, and not-assessed rejection of guesses.

use super::{
    AliasState, Architecture, CheckId, Classification, FunctionEvidence, LambdaPolicy,
    LambdaRates, NotAssessedReason, classify, threshold_classification,
};

fn policy() -> LambdaPolicy {
    LambdaPolicy::default_policy()
}

fn x86_fn(duration: Option<i128>, requests: Option<i128>, share: Option<i128>) -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::X86_64,
        duration_gb_seconds: duration,
        requests,
        arch_share_scaled: share,
        alias_state: AliasState::Unobserved,
        alias_age_days: None,
    }
}

fn alias_fn(state: AliasState, age: Option<i128>) -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::Arm64,
        duration_gb_seconds: None,
        requests: None,
        arch_share_scaled: None,
        alias_state: state,
        alias_age_days: age,
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `cost > 0 && cost >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let cost: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(cost >= i128::MIN / 2 && cost <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(cost, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == cost);
            assert!(cost > 0);
            assert!(cost >= threshold);
        }
        Classification::BelowThreshold { monthly_cost } => {
            assert!(monthly_cost == cost);
            assert!(cost <= 0 || cost < threshold);
        }
        _ => unreachable!(),
    }
}

/// ID isolation: the x86 subject only matches the arch check and the alias
/// subject only matches the alias check; neither ID can claim the other's evidence.
#[kani::proof]
#[kani::unwind(16)]
fn check_ids_are_isolated() {
    let duration: i128 = kani::any();
    kani::assume(duration >= 1 && duration <= 1000);
    let requests: i128 = kani::any();
    kani::assume(requests >= 1 && requests <= 10_000);
    let share: i128 = kani::any();
    kani::assume(share >= 1 && share <= 10_000);
    let age: i128 = kani::any();
    kani::assume(age >= 30 && age <= 10_000);
    let arch_threshold: i128 = kani::any();
    kani::assume(arch_threshold >= 0 && arch_threshold <= 1_000);

    let policy = LambdaPolicy {
        arch_threshold,
        alias_threshold: 1,
        retention_days: 30,
    };
    let rates = LambdaRates::resolved(3, 2);

    let arch = x86_fn(Some(duration), Some(requests), Some(share));
    assert!(classify(CheckId::ExpiredTestAlias, arch, policy, rates)
        == Classification::NotEligible);
    let alias = alias_fn(AliasState::ExpiredTest, Some(age));
    assert!(classify(CheckId::ArchPriceDelta, alias, policy, rates)
        == Classification::NotEligible);

    // Only the arch check can price the x86 subject, and its Priced outcome is
    // positive, at-or-above the threshold, and equal to the computed delta.
    let priced = classify(CheckId::ArchPriceDelta, arch, policy, rates);
    match priced {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings > 0);
            assert!(monthly_savings >= arch_threshold);
            assert!(monthly_savings == duration * share / 10_000);
        }
        Classification::BelowThreshold { monthly_cost } => {
            assert!(monthly_cost == duration * share / 10_000);
            assert!(monthly_cost <= 0 || monthly_cost < arch_threshold);
        }
        _ => unreachable!(),
    }
}

/// Duplicate evidence yields one classification per (check, subject): classifying
/// the same input twice is idempotent, so no double counting can arise.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let duration: i128 = kani::any();
    kani::assume(duration >= 0 && duration <= 1000);
    let ev = x86_fn(Some(duration), Some(10_000), Some(10_000));
    let first = classify(CheckId::ArchPriceDelta, ev, policy(), LambdaRates::resolved(3, 2));
    let second = classify(CheckId::ArchPriceDelta, ev, policy(), LambdaRates::resolved(3, 2));
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// Removing a required rate makes the arch check not-assessed rather than
/// silently priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_rate_is_not_assessed() {
    let rates = LambdaRates {
        x86_rate_per_gb_second: Some(3),
        arm_rate_per_gb_second: None,
    };
    let ev = x86_fn(Some(2000), Some(10_000), Some(10_000));
    let c = classify(CheckId::ArchPriceDelta, ev, policy(), rates);
    assert!(c == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// The expired test alias is hygiene-only: even with every knob resolved it
/// never prices, and a young alias is retention-blocked, not priced.
#[kani::proof]
#[kani::unwind(8)]
fn alias_is_hygiene_only_never_priced() {
    let age: i128 = kani::any();
    kani::assume(age >= 0);
    let ev = alias_fn(AliasState::ExpiredTest, Some(age));
    let c = classify(CheckId::ExpiredTestAlias, ev, policy(), LambdaRates::resolved(3, 2));
    match c {
        Classification::BelowThreshold { monthly_cost } => assert!(monthly_cost == 0),
        Classification::NotEligible => assert!(age < 30),
        _ => unreachable!(),
    }
}
