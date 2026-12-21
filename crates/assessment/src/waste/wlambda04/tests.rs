use super::decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason, classify, threshold_classification,
};

const THRESHOLD: i128 = 10_000_000; // USD 10 in micros.
const RATE: i128 = 1_000; // USD micros per GB-second.
const RETENTION_DAYS: i128 = 30;
const MIN_LOOKBACK_DAYS: i128 = 7;

fn policy() -> LambdaPolicy {
    LambdaPolicy {
        retry_threshold: THRESHOLD,
        recursion_threshold: THRESHOLD,
        min_lookback_days: MIN_LOOKBACK_DAYS,
        retention_days: RETENTION_DAYS,
    }
}

fn resolved() -> LambdaRates {
    LambdaRates::resolved(RATE)
}

fn missing() -> LambdaRates {
    LambdaRates::unresolved()
}

/// Table-driven evidence builder: every control is one row.
#[allow(clippy::too_many_arguments)]
fn evidence(
    class: FunctionClass,
    retries_observed: bool,
    retry_count: i128,
    recursion_observed: bool,
    recursive_cycles: i128,
    retry_gb_seconds: Option<i128>,
    recursive_gb_seconds: Option<i128>,
    lookback_days: Option<i128>,
) -> LambdaEvidence {
    LambdaEvidence {
        function_class: class,
        retries_observed,
        retry_count,
        recursion_observed,
        recursive_cycles,
        retry_gb_seconds,
        recursive_gb_seconds,
        lookback_days,
        deployed_identity: Some([7; 32]),
    }
}

fn retry_priced() -> LambdaEvidence {
    evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(10_000),
        None,
        Some(RETENTION_DAYS),
    )
}

fn recursion_priced() -> LambdaEvidence {
    evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        true,
        500,
        None,
        Some(12_000),
        Some(RETENTION_DAYS),
    )
}

fn priced(savings: i128) -> Classification {
    Classification::Priced {
        monthly_savings: savings,
    }
}

fn below(cost: i128) -> Classification {
    Classification::BelowThreshold { monthly_cost: cost }
}

fn na(reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed(reason)
}

// ---------------------------------------------------------------------
// Positive: each ID isolates its deployed Lambda example.
// ---------------------------------------------------------------------

#[test]
fn retry_happy_path_prices_only_retry_id() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            retry_priced(),
            policy(),
            resolved()
        ),
        priced(10_000_000)
    );
}

#[test]
fn recursion_happy_path_prices_only_recursion_id() {
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            recursion_priced(),
            policy(),
            resolved()
        ),
        priced(12_000_000)
    );
}

#[test]
fn retry_signal_never_matches_recursion_check() {
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            retry_priced(),
            policy(),
            resolved()
        ),
        Classification::NotEligible
    );
}

#[test]
fn recursion_signal_never_matches_retry_check() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            recursion_priced(),
            policy(),
            resolved()
        ),
        Classification::NotEligible
    );
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::HighRetrySpend.as_str(),
        "wlambda04.high_retry_spend"
    );
    assert_eq!(
        CheckId::RecursiveInvocationCost.as_str(),
        "wlambda04.recursive_invocation_cost"
    );
}

#[test]
fn check_sources_and_units_are_stable() {
    assert_eq!(
        CheckId::HighRetrySpend.source_unit(),
        ("lambda:GetFunctionConfiguration+CloudWatch", "GB-second")
    );
    assert_eq!(
        CheckId::RecursiveInvocationCost.source_unit(),
        ("lambda:GetFunctionRecursionConfig+CloudWatch", "GB-second")
    );
}

// ---------------------------------------------------------------------
// Near-miss: threshold boundary either side.
// ---------------------------------------------------------------------

#[test]
fn retry_exactly_at_threshold_is_priced() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(THRESHOLD / RATE),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        priced(THRESHOLD)
    );
}

#[test]
fn retry_just_below_threshold_is_below() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(THRESHOLD / RATE - 1),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        below(THRESHOLD - RATE)
    );
}

#[test]
fn recursion_exactly_at_threshold_is_priced() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        true,
        1,
        None,
        Some(THRESHOLD / RATE),
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        priced(THRESHOLD)
    );
}

#[test]
fn recursion_just_below_threshold_is_below() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        true,
        1,
        None,
        Some(THRESHOLD / RATE - 1),
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        below(THRESHOLD - RATE)
    );
}

#[test]
fn zero_cost_is_below_threshold_not_priced() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        0,
        false,
        0,
        Some(0),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        below(0)
    );
}

#[test]
fn invalid_policy_is_not_assessed_for_each_check() {
    let e = retry_priced();
    let invalid = LambdaPolicy {
        retry_threshold: 0,
        ..policy()
    };
    for check in [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost] {
        assert_eq!(
            classify(check, e, invalid, resolved()),
            na(NotAssessedReason::InvalidPolicy)
        );
    }
}

#[test]
fn policy_table_has_distinct_cost_signals_and_monthly_period() {
    assert_eq!(super::super::POLICY_TABLE[0].id, CheckId::HighRetrySpend);
    assert_eq!(
        super::super::POLICY_TABLE[1].id,
        CheckId::RecursiveInvocationCost
    );
    assert!(super::super::POLICY_TABLE.iter().all(|entry| {
        entry.eligible_kind.contains("Lambda::Function")
            && entry.aws_source.contains("CloudWatch")
            && entry.units.contains("GB-seconds per month")
            && entry.threshold.contains("USD 10 per month")
            && !entry.remediation.contains("automatic")
    }));
}

#[test]
fn nonpositive_threshold_never_flags_loss() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        1,
        false,
        0,
        Some(1),
        None,
        Some(RETENTION_DAYS),
    );
    let lossy_policy = LambdaPolicy {
        retry_threshold: 0,
        ..policy()
    };
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, lossy_policy, resolved()),
        na(NotAssessedReason::InvalidPolicy)
    );
    let negative_policy = LambdaPolicy {
        retry_threshold: -1,
        ..policy()
    };
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, negative_policy, resolved()),
        na(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn threshold_decision_is_exclusive() {
    assert_eq!(
        threshold_classification(THRESHOLD, THRESHOLD),
        priced(THRESHOLD)
    );
    assert_eq!(
        threshold_classification(THRESHOLD - 1, THRESHOLD),
        below(THRESHOLD - 1)
    );
    assert_eq!(threshold_classification(0, THRESHOLD), below(0));
    assert_eq!(threshold_classification(-1, THRESHOLD), below(-1));
}

// ---------------------------------------------------------------------
// Retention / lookback windows.
// ---------------------------------------------------------------------

#[test]
fn lookback_below_retention_blocks_cleanup_guidance() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(1_000_000),
        None,
        Some(RETENTION_DAYS - 1),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        Classification::NotEligible
    );
}

#[test]
fn recursion_lookback_below_retention_blocks_guidance() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        true,
        10,
        None,
        Some(1_000_000),
        Some(RETENTION_DAYS - 1),
    );
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        Classification::NotEligible
    );
}

#[test]
fn lookback_exactly_retention_allows_guidance() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(THRESHOLD / RATE),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        priced(THRESHOLD)
    );
}

#[test]
fn lookback_below_min_interval_is_not_assessed() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(THRESHOLD / RATE),
        None,
        Some(MIN_LOOKBACK_DAYS - 1),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::InvalidLookback)
    );
}

#[test]
fn lookback_exactly_min_interval_passes_interval_gate() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        10_000,
        false,
        0,
        Some(THRESHOLD / RATE),
        None,
        Some(MIN_LOOKBACK_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        Classification::NotEligible,
        "priced but inside the retention grace window"
    );
}

// ---------------------------------------------------------------------
// Insufficient evidence: unknown is never zero, never negative.
// ---------------------------------------------------------------------

#[test]
fn missing_retry_quantity_is_not_assessed_not_zero() {
    let mut e = retry_priced();
    e.retry_gb_seconds = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::MissingQuantity)
    );
}

#[test]
fn missing_recursion_quantity_is_not_assessed_not_zero() {
    let mut e = recursion_priced();
    e.recursive_gb_seconds = None;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        na(NotAssessedReason::MissingQuantity)
    );
}

#[test]
fn missing_lookback_interval_is_not_assessed() {
    let mut e = retry_priced();
    e.lookback_days = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::MissingLookback)
    );
    let mut r = recursion_priced();
    r.lookback_days = None;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, r, policy(), resolved()),
        na(NotAssessedReason::MissingLookback)
    );
}

#[test]
fn observed_retry_without_positive_retry_count_is_not_assessed() {
    let mut e = retry_priced();
    e.retry_count = 0;
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::InvalidRetryCount)
    );
}

#[test]
fn observed_recursion_without_positive_cycle_count_is_not_assessed() {
    let mut e = recursion_priced();
    e.recursive_cycles = 0;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        na(NotAssessedReason::InvalidRecursionCount)
    );
}
#[test]
fn missing_rate_is_not_assessed() {
    assert_eq!(
        classify(CheckId::HighRetrySpend, retry_priced(), policy(), missing()),
        na(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            recursion_priced(),
            policy(),
            missing()
        ),
        na(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_deployed_identity_is_not_assessed() {
    let mut e = retry_priced();
    e.deployed_identity = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::MissingDeployedIdentity)
    );
    let mut r = recursion_priced();
    r.deployed_identity = None;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, r, policy(), resolved()),
        na(NotAssessedReason::MissingDeployedIdentity)
    );
}

#[test]
fn retries_not_observed_is_not_eligible_not_assessed() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        false,
        0,
        Some(1_000_000),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        Classification::NotEligible
    );
}

#[test]
fn recursion_not_observed_is_not_eligible_not_assessed() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        false,
        0,
        None,
        Some(1_000_000),
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        Classification::NotEligible
    );
}

#[test]
fn missing_lookback_is_unknown_even_without_a_signal() {
    let retry = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        false,
        0,
        None,
        None,
        None,
    );
    let recursion = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        false,
        0,
        None,
        None,
        None,
    );
    for (check, e) in [
        (CheckId::HighRetrySpend, retry),
        (CheckId::RecursiveInvocationCost, recursion),
    ] {
        assert_eq!(
            classify(check, e, policy(), resolved()),
            na(NotAssessedReason::MissingLookback)
        );
    }
}

#[test]
fn short_lookback_is_unknown_even_without_a_signal() {
    let e = evidence(
        FunctionClass::DeployedFunction,
        false,
        0,
        false,
        0,
        None,
        None,
        Some(MIN_LOOKBACK_DAYS - 1),
    );
    for check in [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost] {
        assert_eq!(
            classify(check, e, policy(), resolved()),
            na(NotAssessedReason::InvalidLookback)
        );
    }
}

#[test]
fn non_deployed_kind_is_active_counterexample() {
    let e = evidence(
        FunctionClass::Other,
        true,
        10_000,
        true,
        10,
        Some(1_000_000),
        Some(1_000_000),
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        Classification::NotEligible
    );
}

// ---------------------------------------------------------------------
// Invalid evidence.
// ---------------------------------------------------------------------

#[test]
fn negative_retry_quantity_is_invalid() {
    let mut e = retry_priced();
    e.retry_gb_seconds = Some(-1);
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_recursion_quantity_is_invalid() {
    let mut e = recursion_priced();
    e.recursive_gb_seconds = Some(-1);
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_lookback_is_invalid() {
    let mut e = retry_priced();
    e.lookback_days = Some(-1);
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::InvalidLookback)
    );
}

#[test]
fn negative_retry_count_is_invalid() {
    let mut e = retry_priced();
    e.retry_count = -1;
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_recursion_cycles_is_invalid() {
    let mut e = recursion_priced();
    e.recursive_cycles = -1;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, e, policy(), resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let big = i128::MAX;
    let e = evidence(
        FunctionClass::DeployedFunction,
        true,
        1,
        false,
        0,
        Some(big),
        None,
        Some(RETENTION_DAYS),
    );
    assert_eq!(
        classify(CheckId::HighRetrySpend, e, policy(), resolved()),
        na(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn unresolved_rate_is_not_resolved() {
    let rates = LambdaRates::unresolved();
    assert_eq!(
        classify(CheckId::HighRetrySpend, retry_priced(), policy(), rates),
        na(NotAssessedReason::MissingRate)
    );
}

#[test]
fn negative_retention_policy_is_not_assessed() {
    // A policy with a negative retention window is a caller error; the gate
    // still refuses below-interval pricing through the min-lookback rule.
    let broken = LambdaPolicy {
        retention_days: -1,
        ..policy()
    };
    let e = retry_priced();
    let result = classify(CheckId::HighRetrySpend, e, broken, resolved());
    assert_eq!(result, na(NotAssessedReason::InvalidPolicy));
}
