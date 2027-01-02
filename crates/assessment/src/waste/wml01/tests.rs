use super::policy::{POLICIES, Signal};
use super::quote::{ELIGIBLE_SERVICE_CODE, pricing_scope_digest};
use super::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, NotAssessedReason, OBSERVATION_DAYS,
    RateQuote, SignalSource, classify, required_minimum_replicas,
};

fn evidence(
    check: CheckId,
    configured_min_replicas: u64,
    values: &[Option<i128>; OBSERVATION_DAYS],
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some([7; 32]),
        period: Some(30),
        evidence_reference: Some([8; 32]),
        finding_id: Some([10; 32]),
        kind: ELIGIBLE_KIND,
        source: Some(match check {
            CheckId::IdleEndpoint => SignalSource::CloudWatchDailyInvocations,
            CheckId::OversizedInferenceMinimum => SignalSource::CloudWatchDailyP95Concurrency,
        }),
        daily_invocations: (check == CheckId::IdleEndpoint).then_some(*values),
        daily_p95_concurrent_requests: (check == CheckId::OversizedInferenceMinimum)
            .then_some(*values),
        configured_min_replicas: Some(configured_min_replicas),
        instance_type_digest: Some([9; 32]),
        standby_owner: Some(false),
        production_or_scheduled: Some(false),
        excluded_capacity_floor: false,
    }
}

fn quote(
    baseline: u64,
    alternative: u64,
    baseline_price: i128,
    alternative_price: i128,
) -> RateQuote {
    let binding = super::decision::QuoteBinding::new(
        [7; 32],
        [10; 32],
        [8; 32],
        30,
        [9; 32],
        baseline,
        alternative,
    )
    .unwrap_or_else(|| panic!("test fixture quantities must produce a binding"));
    RateQuote::paired(
        &binding,
        baseline_price,
        alternative_price,
        &pricing_scope_digest("us-east-1", ELIGIBLE_SERVICE_CODE),
    )
}

#[test]
fn identifiers_are_the_literal_contract_ids() {
    assert_eq!(CheckId::IdleEndpoint.as_str(), "ml.idle_sagemaker_endpoint");
    assert_eq!(
        CheckId::IdleEndpoint.finding_rule_id(),
        b"ml.idle_sagemaker_endpoint"
    );
    assert_eq!(
        CheckId::OversizedInferenceMinimum.as_str(),
        "ml.oversized_inference_minimum"
    );
    assert_eq!(
        CheckId::OversizedInferenceMinimum.finding_rule_id(),
        b"ml.oversized_inference_minimum"
    );
}

#[test]
fn policy_contains_only_contract_observation_and_capacity_rules() {
    assert_eq!(POLICIES.len(), 2);
    assert_eq!(POLICIES[0].signal, Signal::ZeroInvocationsForCompleteWindow);
    assert_eq!(
        POLICIES[1].signal,
        Signal::MinimumExceedsP95DerivedRequiredMinimum
    );
    assert!(POLICIES.iter().all(|policy| policy.observation_days == 30));
    assert!(POLICIES.iter().all(|policy| {
        !policy
            .required_fields
            .iter()
            .any(|field| field.contains("threshold"))
    }));
}

#[test]
fn idle_requires_every_day_to_be_zero_and_no_standby_owner() {
    let valid = evidence(CheckId::IdleEndpoint, 4, &[Some(0); OBSERVATION_DAYS]);
    assert_eq!(
        classify(CheckId::IdleEndpoint, &valid, quote(4, 0, 10_000, 0)),
        Classification::Priced {
            monthly_savings_micros: 10_000
        }
    );
    let one_invocation = [Some(0); OBSERVATION_DAYS];
    let mut inner_one_invocation = one_invocation;
    inner_one_invocation[29] = Some(1);
    let active = evidence(CheckId::IdleEndpoint, 4, &inner_one_invocation);
    assert_eq!(
        classify(CheckId::IdleEndpoint, &active, quote(4, 0, 10_000, 0)),
        Classification::NotEligible
    );
    let mut missing_day = [Some(0); OBSERVATION_DAYS];
    missing_day[29] = None;
    let missing = evidence(CheckId::IdleEndpoint, 4, &missing_day);
    assert_eq!(
        classify(CheckId::IdleEndpoint, &missing, quote(4, 0, 10_000, 0)),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let standby = EndpointEvidence {
        standby_owner: Some(true),
        ..valid
    };
    assert_eq!(
        classify(CheckId::IdleEndpoint, &standby, quote(4, 0, 10_000, 0)),
        Classification::NotEligible
    );
    let unknown_owner = EndpointEvidence {
        standby_owner: None,
        ..valid
    };
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &unknown_owner,
            quote(4, 0, 10_000, 0)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStandbyOwnership)
    );
}

#[test]
fn oversized_required_minimum_uses_exact_ceil_of_five_fourths() {
    assert_eq!(required_minimum_replicas(2), Some(3));
    assert_eq!(required_minimum_replicas(3), Some(4));
    assert_eq!(required_minimum_replicas(0), Some(0));
    assert_eq!(required_minimum_replicas(-1), None);
    assert_eq!(required_minimum_replicas(i128::MAX), None);
    let samples = [Some(0); OBSERVATION_DAYS];
    assert_eq!(super::decision::complete_daily_p95(&samples), Some(0));
    let mut near_rank = [Some(0); OBSERVATION_DAYS];
    near_rank[28] = Some(2);
    near_rank[29] = Some(100);
    assert_eq!(super::decision::complete_daily_p95(&near_rank), Some(2));
    let p95_at_required = evidence(
        CheckId::OversizedInferenceMinimum,
        3,
        &[Some(2); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &p95_at_required,
            quote(3, 3, 4_000, 3_000)
        ),
        Classification::NotEligible
    );
    let p95_two = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(2); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &p95_two,
            quote(4, 3, 4_000, 3_000)
        ),
        Classification::Priced {
            monthly_savings_micros: 1_000
        }
    );
    let p95_three = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(3); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &p95_three,
            quote(4, 4, 4_000, 4_000)
        ),
        Classification::NotEligible
    );
    let mut incomplete = [Some(2); OBSERVATION_DAYS];
    incomplete[5] = None;
    let missing = evidence(CheckId::OversizedInferenceMinimum, 4, &incomplete);
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &missing,
            quote(4, 3, 4_000, 3_000)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn any_positive_paired_quote_delta_is_priced_without_a_savings_floor() {
    let valid = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(2); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &valid,
            quote(4, 3, 4_000, 3_999)
        ),
        Classification::Priced {
            monthly_savings_micros: 1
        },
    );
    let unverified = RateQuote {
        binding: None,
        ..quote(4, 3, 4_000, 3_999)
    };
    assert_eq!(
        classify(CheckId::OversizedInferenceMinimum, &valid, unverified),
        Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding),
    );
}

#[test]
fn oversized_honours_standby_and_production_exclusions() {
    let valid = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(2); OBSERVATION_DAYS],
    );
    let priced = quote(4, 3, 4_000, 3_000);
    let standby = EndpointEvidence {
        standby_owner: Some(true),
        ..valid
    };
    assert_eq!(
        classify(CheckId::OversizedInferenceMinimum, &standby, priced),
        Classification::NotEligible
    );
    let production = EndpointEvidence {
        production_or_scheduled: Some(true),
        ..valid
    };
    assert_eq!(
        classify(CheckId::OversizedInferenceMinimum, &production, priced),
        Classification::NotEligible
    );
    let unknown_owner = EndpointEvidence {
        standby_owner: None,
        ..valid
    };
    assert_eq!(
        classify(CheckId::OversizedInferenceMinimum, &unknown_owner, priced),
        Classification::NotAssessed(NotAssessedReason::MissingStandbyOwnership)
    );
}

#[test]
fn only_bound_paired_quotes_create_avoidable_delta_and_exclusions_apply() {
    let valid = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(2); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &valid,
            RateQuote::unbound(Some(4_000), Some(3_000))
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding)
    );
    let excluded = EndpointEvidence {
        excluded_capacity_floor: true,
        ..valid
    };
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &excluded,
            quote(4, 3, 4_000, 3_000)
        ),
        Classification::NotEligible
    );
    let identity_mismatch = quote(3, 2, 4_000, 3_000);
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &valid,
            identity_mismatch
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding)
    );
}

#[test]
fn classify_rejects_quote_priced_for_another_instance_type() {
    let binding = super::decision::QuoteBinding::new([7; 32], [10; 32], [8; 32], 30, [5; 32], 4, 0)
        .unwrap_or_else(|| panic!("test fixture quantities must produce a binding"));
    let other_instance = RateQuote::paired(
        &binding,
        4_000,
        0,
        &pricing_scope_digest("us-east-1", ELIGIBLE_SERVICE_CODE),
    );
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(CheckId::IdleEndpoint, 4, &[Some(0); OBSERVATION_DAYS]),
            other_instance
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding)
    );
}

#[test]
fn equal_quotes_are_never_priced() {
    let oversized = evidence(
        CheckId::OversizedInferenceMinimum,
        4,
        &[Some(2); OBSERVATION_DAYS],
    );
    let idle = evidence(CheckId::IdleEndpoint, 4, &[Some(0); OBSERVATION_DAYS]);
    for cost in [0, 4_000] {
        assert_eq!(
            classify(
                CheckId::OversizedInferenceMinimum,
                &oversized,
                quote(4, 3, cost, cost)
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(CheckId::IdleEndpoint, &idle, quote(4, 0, cost, cost)),
            Classification::NotEligible
        );
    }
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized,
            quote(4, 3, 4_000, 3_999)
        ),
        Classification::Priced {
            monthly_savings_micros: 1
        }
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized,
            quote(4, 3, 4_000, 4_001)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}
