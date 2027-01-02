use super::decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason, WINDOW_DAYS, classify, savings_classification,
};

const RATE: i128 = 1_000;

fn policy() -> LambdaPolicy {
    LambdaPolicy::default_policy()
}

fn resolved() -> LambdaRates {
    LambdaRates::resolved(RATE * 10_000)
}

fn retry_priced() -> LambdaEvidence {
    LambdaEvidence {
        function_class: FunctionClass::DeployedFunction,
        retries_observed: Some(true),
        retry_count: 10_000,
        dlq_async_complete: Some(true),
        recursion_observed: Some(false),
        recursive_chain_depth: 0,
        recursion_guard_complete: None,
        retry_gb_seconds: Some(10_000),
        recursive_gb_seconds: None,
        lookback_days: Some(WINDOW_DAYS),
        deployed_identity: Some([7; 32]),
    }
}

fn recursion_priced() -> LambdaEvidence {
    LambdaEvidence {
        function_class: FunctionClass::DeployedFunction,
        retries_observed: Some(false),
        retry_count: 0,
        dlq_async_complete: None,
        recursion_observed: Some(true),
        recursive_chain_depth: 500,
        recursion_guard_complete: Some(true),
        retry_gb_seconds: None,
        recursive_gb_seconds: Some(12_000),
        lookback_days: Some(WINDOW_DAYS),
        deployed_identity: Some([7; 32]),
    }
}

fn priced(savings: i128) -> Classification {
    Classification::Priced {
        window_savings: savings,
    }
}

fn below(cost: i128) -> Classification {
    Classification::BelowThreshold { window_cost: cost }
}

fn na(reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed(reason)
}

#[test]
fn retry_happy_path_prices_only_retry_id() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            &retry_priced(),
            policy(),
            &resolved()
        ),
        priced(10_000_000)
    );
}

#[test]
fn recursion_happy_path_prices_only_recursion_id() {
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            &recursion_priced(),
            policy(),
            &resolved()
        ),
        priced(12_000_000)
    );
}

#[test]
fn retry_signal_never_matches_recursion_check() {
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            &retry_priced(),
            policy(),
            &resolved()
        ),
        Classification::NotEligible
    );
}

#[test]
fn recursion_signal_never_matches_retry_check() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            &recursion_priced(),
            policy(),
            &resolved()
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
        "wlambda04.recursive_invocation_cost_signal"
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
        (
            "lambda:GetFunctionRecursionConfig+correlated invocation records",
            "Count (same-ARN chain depth)"
        )
    );
}

#[test]
fn retry_at_minimum_count_prices_the_window_cost() {
    let mut e = retry_priced();
    e.retry_count = 100;
    e.retry_gb_seconds = Some(10_000);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        priced(10_000_000)
    );
}

#[test]
fn retry_below_minimum_count_is_not_eligible() {
    let mut e = retry_priced();
    e.retry_count = 99;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn recursion_below_chain_depth_minimum_is_not_eligible() {
    let mut e = recursion_priced();
    e.recursive_chain_depth = 9;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
        Classification::NotEligible
    );
    e.recursive_chain_depth = 10;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
        priced(12_000_000)
    );
}

#[test]
fn priced_amount_is_billed_quantity_times_rate_with_no_projection() {
    let mut e = retry_priced();
    e.retry_gb_seconds = Some(7);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        priced(7_000)
    );
}

#[test]
fn zero_window_cost_is_below_threshold_not_priced() {
    let mut e = retry_priced();
    e.retry_gb_seconds = Some(0);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        below(0)
    );
}

#[test]
fn savings_classification_publishes_only_positive_cost() {
    assert_eq!(savings_classification(1), priced(1));
    assert_eq!(savings_classification(0), below(0));
    assert_eq!(savings_classification(-1), below(-1));
}

#[test]
fn lookback_must_be_exactly_one_window() {
    for lookback in [Some(0), Some(-1), Some(2), Some(30)] {
        for (check, mut e) in [
            (CheckId::HighRetrySpend, retry_priced()),
            (CheckId::RecursiveInvocationCost, recursion_priced()),
        ] {
            e.lookback_days = lookback;
            assert_eq!(
                classify(check, &e, policy(), &resolved()),
                na(NotAssessedReason::InvalidLookback),
                "lookback {lookback:?} for {check:?}"
            );
        }
    }
}

#[test]
fn missing_lookback_with_observed_signal_is_not_assessed() {
    for (check, mut e) in [
        (CheckId::HighRetrySpend, retry_priced()),
        (CheckId::RecursiveInvocationCost, recursion_priced()),
    ] {
        e.lookback_days = None;
        assert_eq!(
            classify(check, &e, policy(), &resolved()),
            na(NotAssessedReason::MissingLookback)
        );
    }
}

#[test]
fn missing_retry_dlq_async_completeness_is_not_assessed() {
    for dlq in [None, Some(false)] {
        let mut e = retry_priced();
        e.dlq_async_complete = dlq;
        assert_eq!(
            classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
            na(NotAssessedReason::MissingObservation),
            "dlq completeness {dlq:?}"
        );
    }
}

#[test]
fn missing_recursion_guard_state_is_not_assessed() {
    for guard in [None, Some(false)] {
        let mut e = recursion_priced();
        e.recursion_guard_complete = guard;
        assert_eq!(
            classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
            na(NotAssessedReason::MissingObservation),
            "recursion guard state {guard:?}"
        );
    }
}

#[test]
fn missing_retry_quantity_is_not_assessed_not_zero() {
    let mut e = retry_priced();
    e.retry_gb_seconds = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        na(NotAssessedReason::MissingQuantity)
    );
}

#[test]
fn missing_recursion_quantity_is_not_assessed_not_zero() {
    let mut e = recursion_priced();
    e.recursive_gb_seconds = None;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
        na(NotAssessedReason::MissingQuantity)
    );
}

#[test]
fn missing_lookback_without_signal_is_not_eligible() {
    let mut r = retry_priced();
    r.retries_observed = Some(false);
    r.lookback_days = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &r, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn unknown_signal_observation_is_not_assessed() {
    let mut e = retry_priced();
    e.retries_observed = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        na(NotAssessedReason::MissingObservation)
    );
    let mut next_e = recursion_priced();
    next_e.recursion_observed = None;
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            &next_e,
            policy(),
            &resolved()
        ),
        na(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn invalid_policy_is_not_assessed_for_each_check() {
    let invalid_retry = LambdaPolicy {
        retry_count_min: 0,
        ..policy()
    };
    let invalid_recursion = LambdaPolicy {
        recursion_depth_min: 0,
        ..policy()
    };
    for check in [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost] {
        for invalid in [invalid_retry, invalid_recursion] {
            assert_eq!(
                classify(check, &retry_priced(), invalid, &resolved()),
                na(NotAssessedReason::InvalidPolicy)
            );
        }
    }
}

#[test]
fn policy_table_describes_one_window_and_both_cost_signals() {
    assert_eq!(super::POLICY_TABLE[0].id, CheckId::HighRetrySpend);
    assert_eq!(super::POLICY_TABLE[1].id, CheckId::RecursiveInvocationCost);
    for entry in super::POLICY_TABLE {
        assert_eq!(entry.eligible_kind, "AWS::Lambda::Function (deployed)");
        assert!(entry.lookback.contains("Exactly one complete 24h window"));
        assert!(
            entry
                .lookback
                .ends_with("the daily amount is multiplied by 30 for the monthly report")
        );
        for text in [
            entry.aws_source,
            entry.units,
            entry.signal,
            entry.threshold,
            entry.exclusions,
            entry.remediation,
        ] {
            assert!(
                !text.contains("month"),
                "policy text projects a period: {text}"
            );
            assert!(
                !text.contains("USD 10"),
                "policy text has a dollar floor: {text}"
            );
        }
        match entry.id {
            CheckId::HighRetrySpend => {
                assert!(entry.aws_source.contains("CloudWatch"));
                assert_eq!(
                    entry.threshold,
                    "At least 100 retry attempts in the window; a positive priced amount is published, with no minimum dollar threshold"
                );
                assert_eq!(
                    entry.units,
                    "billed GB-seconds of the one evidenced 24h window; USD micros per GB-second"
                );
                assert_eq!(
                    entry.signal,
                    "At least 100 retry attempts in the window with complete DLQ/async metrics; savings are billed GB-seconds of that window times the resolved rate"
                );
                assert_eq!(
                    entry.remediation,
                    "Review retry behavior, destinations and invocation fan-out; no automatic change"
                );
            }
            CheckId::RecursiveInvocationCost => {
                assert!(entry.aws_source.contains("correlated invocation records"));
                assert_eq!(
                    entry.threshold,
                    "Chain depth of at least 10 in one request chain; a positive priced amount is published, with no minimum dollar threshold; chain depth alone is never priced"
                );
                assert_eq!(
                    entry.units,
                    "same-ARN recursive chain depth (Count) and billed GB-seconds of the same one 24h window; USD micros per GB-second"
                );
                assert_eq!(
                    entry.signal,
                    "Same-ARN chain depth of at least 10 in one request chain with recursion-guard state evidenced; savings are billed GB-seconds of that window times the resolved rate"
                );
                assert_eq!(
                    entry.remediation,
                    "Review recursive triggers and invocation depth; protect data before changing triggers"
                );
            }
        }
    }
}

#[test]
fn missing_retry_quantity_with_no_retry_signal_is_not_eligible() {
    let mut e = retry_priced();
    e.retries_observed = Some(false);
    e.retry_gb_seconds = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn missing_rate_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            &retry_priced(),
            policy(),
            &LambdaRates::unresolved()
        ),
        na(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::RecursiveInvocationCost,
            &recursion_priced(),
            policy(),
            &LambdaRates::unresolved()
        ),
        na(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_deployed_identity_is_not_assessed() {
    let mut e = retry_priced();
    e.deployed_identity = None;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        na(NotAssessedReason::MissingDeployedIdentity)
    );
    let mut r = recursion_priced();
    r.deployed_identity = None;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &r, policy(), &resolved()),
        na(NotAssessedReason::MissingDeployedIdentity)
    );
}

#[test]
fn retries_not_observed_is_not_eligible_not_assessed() {
    let mut e = retry_priced();
    e.retries_observed = Some(false);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn recursion_not_observed_is_not_eligible_not_assessed() {
    let mut e = recursion_priced();
    e.recursion_observed = Some(false);
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn non_deployed_kind_is_not_eligible_for_either_check() {
    let mut e = retry_priced();
    e.function_class = FunctionClass::Other;
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        Classification::NotEligible
    );
    let mut r = recursion_priced();
    r.function_class = FunctionClass::Other;
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &r, policy(), &resolved()),
        Classification::NotEligible
    );
}

#[test]
fn negative_retry_quantity_is_invalid() {
    let mut e = retry_priced();
    e.retry_gb_seconds = Some(-1);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_recursion_quantity_is_invalid() {
    let mut e = recursion_priced();
    e.recursive_gb_seconds = Some(-1);
    assert_eq!(
        classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
        na(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn observed_retry_without_positive_retry_count_is_not_assessed() {
    for count in [0, -1] {
        let mut e = retry_priced();
        e.retry_count = count;
        assert_eq!(
            classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
            na(NotAssessedReason::InvalidRetryCount)
        );
    }
}

#[test]
fn observed_recursion_without_positive_chain_depth_is_not_assessed() {
    for depth in [0, -1] {
        let mut e = recursion_priced();
        e.recursive_chain_depth = depth;
        assert_eq!(
            classify(CheckId::RecursiveInvocationCost, &e, policy(), &resolved()),
            na(NotAssessedReason::InvalidRecursionCount)
        );
    }
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let mut e = retry_priced();
    e.retry_gb_seconds = Some(i128::MAX);
    assert_eq!(
        classify(CheckId::HighRetrySpend, &e, policy(), &resolved()),
        na(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn unresolved_rate_is_not_resolved() {
    assert_eq!(
        classify(
            CheckId::HighRetrySpend,
            &retry_priced(),
            policy(),
            &LambdaRates::unresolved()
        ),
        na(NotAssessedReason::MissingRate)
    );
}

#[test]
fn negative_rate_is_invalid_not_missing() {
    let negative = LambdaRates {
        usd_scaled_per_gb_second: Some(-1),
    };
    for (check, evidence) in [
        (CheckId::HighRetrySpend, retry_priced()),
        (CheckId::RecursiveInvocationCost, recursion_priced()),
    ] {
        assert_eq!(
            classify(check, &evidence, policy(), &negative),
            na(NotAssessedReason::InvalidRate)
        );
        assert_eq!(
            classify(check, &evidence, policy(), &LambdaRates::unresolved()),
            na(NotAssessedReason::MissingRate)
        );
        assert_eq!(
            classify(check, &evidence, policy(), &LambdaRates::resolved(0)),
            below(0)
        );
    }
}
