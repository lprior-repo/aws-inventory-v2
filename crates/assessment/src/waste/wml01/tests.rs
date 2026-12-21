//! Table-driven behavioral tests for the wml01 decision core. Every test
//! drives the one real production classifier `classify`; the Verus root
//! proof proves the same symbols, so these are regression guards rather
//! than a parallel model.

use super::decision::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, MIN_LOOKBACK_MINUTES, RateQuote,
    SignalSource, classify, threshold_classification,
};

const RATE: i128 = 1_000;
/// Exactly the idle witness delta (168h * 2 * 1_000 USD micros/hour).
const IDLE_THRESHOLD: i128 = 336_000;
const OVERSIZE_MIN_THRESHOLD: i128 = super::decision::MIN_OVERSIZED_SAVINGS_MICROS;
const MAX_OVERSIZED_INVOCATIONS: i128 = super::decision::MAX_OVERSIZED_INVOCATIONS_PER_MINUTE;
const LOOKBACK: i128 = 7 * 24 * 60;
const SUBJECT: [u8; 32] = [7; 32];
const INSTANCE_TYPE: [u8; 32] = [11; 32];

#[test]
fn policy_table_keeps_ids_signal_units_and_lookback_separate() {
    use super::policy::{EvidenceSource, POLICIES, Signal};

    let evidence_sources = &[
        EvidenceSource::SageMakerEndpointConfiguration,
        EvidenceSource::CloudWatchInvocationMetric,
    ];
    let exclusions = &[
        "incomplete or short lookback",
        "missing endpoint/config or meter evidence",
        "missing or incomplete dependent-resource scope",
        "partial deployment, unknown instance count, or unknown instance type",
        "protected or retained endpoint",
    ];
    let required_fields = &[
        "deployed endpoint identity",
        "assessment period",
        "endpoint configuration and instance type",
        "CloudWatch invocation observations",
        "complete dependent-resource scope observation",
        "complete 7-day observation interval",
        "AWS partition and region",
        "current finding and selected evidence provenance",
        "observed on-demand instance-hours quantity",
        "observed on-demand instance line in current period",
        "current on-demand hourly price line",
    ];
    assert_eq!(POLICIES.len(), 2);
    assert_eq!(POLICIES[0].id, CheckId::IdleEndpoint);
    assert_eq!(POLICIES[0].finding_rule_id, b"wml01.idle_endpoint");
    assert_eq!(POLICIES[0].signal, Signal::ZeroInvocationsPerMinute);
    assert_eq!(POLICIES[0].signal_unit, "invocations per minute");
    assert_eq!(POLICIES[0].minimum_lookback_minutes, MIN_LOOKBACK_MINUTES);
    assert_eq!(POLICIES[0].eligible_kind, ELIGIBLE_KIND);
    assert_eq!(POLICIES[0].evidence_sources, evidence_sources);
    assert_eq!(
        POLICIES[0].pricing_unit,
        "USD per observed instance-hour; quantity cannot exceed the aligned observation interval",
    );
    assert_eq!(POLICIES[0].required_fields, required_fields);
    assert_eq!(POLICIES[0].exclusions, exclusions);
    assert_eq!(
        POLICIES[0].remediation,
        "Review endpoint dependencies, traffic routing, and retention before stopping or deleting.",
    );
    assert_eq!(POLICIES[1].id, CheckId::OversizedInferenceMinimum);
    assert_eq!(
        POLICIES[1].finding_rule_id,
        b"wml01.oversized_inference_min"
    );
    assert_eq!(
        POLICIES[1].signal,
        Signal::NonzeroAtMostInvocationsPerMinute(MAX_OVERSIZED_INVOCATIONS),
    );
    assert_eq!(POLICIES[1].minimum_savings_micros, OVERSIZE_MIN_THRESHOLD,);
    assert_eq!(POLICIES[1].eligible_kind, ELIGIBLE_KIND);
    assert_eq!(POLICIES[1].evidence_sources, evidence_sources);
    assert_eq!(
        POLICIES[1].pricing_unit,
        "USD per removed observed instance-hour; quantity cannot exceed the aligned observation interval",
    );
    assert_eq!(POLICIES[1].minimum_lookback_minutes, MIN_LOOKBACK_MINUTES);
    assert_eq!(POLICIES[1].minimum_savings_micros, OVERSIZE_MIN_THRESHOLD);
    assert_eq!(POLICIES[1].required_fields, required_fields);
    assert_eq!(POLICIES[1].exclusions, exclusions);
    assert_eq!(
        POLICIES[1].remediation,
        "Review per-instance utilization and availability requirements before reducing endpoint capacity.",
    );
}

fn evidence(
    invocations_per_minute: Option<i128>,
    instance_hours: i128,
    instances: u64,
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(SUBJECT),
        period: Some(7),
        kind: ELIGIBLE_KIND,
        source: Some(SignalSource::InvocationMeter),
        invocations_per_minute,
        lookback_minutes: Some(LOOKBACK),
        instance_hours_per_instance: Some(instance_hours),
        deployed_instances: Some(instances),
        instance_type_digest: Some(INSTANCE_TYPE),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(super::decision::DependencyScope::Complete),
    }
}

fn with_field_removed(mut evidence: EndpointEvidence, field: &str) -> EndpointEvidence {
    match field {
        "deployed_digest" => evidence.deployed_digest = None,
        "period" => evidence.period = None,
        "kind" => evidence.kind = "",
        "source" => evidence.source = None,
        "dependency_scope" => evidence.dependency_scope = None,
        "invocations" => evidence.invocations_per_minute = None,
        "lookback" => evidence.lookback_minutes = None,
        "instance_hours" => evidence.instance_hours_per_instance = None,
        "instances" => evidence.deployed_instances = None,
        "instance_type" => evidence.instance_type_digest = None,
        "instance_line" => evidence.instance_line_observed = false,
        unknown => panic!("unknown field {unknown}"),
    }
    evidence
}

// ---------------------------------------------------------------------
// Idle SageMaker endpoint
// ---------------------------------------------------------------------
#[test]
fn idle_endpoint_with_zero_invocations_is_priced_for_its_own_id() {
    // 168 hours * 2 instances * 1_000 micros/hour = 336_000.
    let priced = classify(
        CheckId::IdleEndpoint,
        &evidence(Some(0), 168, 2),
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert_eq!(
        priced,
        Classification::Priced {
            period_savings_micros: 336_000
        }
    );
}

#[test]
fn idle_delta_below_threshold_is_below_threshold_not_priced() {
    let below = classify(
        CheckId::IdleEndpoint,
        &evidence(Some(0), 168, 2),
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD + 1,
    );
    assert_eq!(below, Classification::BelowThreshold);
}
#[test]
fn idle_endpoint_requires_zero_invocations() {
    // A live counterexample (any traffic) never matches the idle signal.
    let active = classify(
        CheckId::IdleEndpoint,
        &evidence(Some(1), 168, 2),
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert_eq!(active, Classification::NotEligible);
}

// ---------------------------------------------------------------------
// Oversized inference minimum
// ---------------------------------------------------------------------
#[test]
fn oversized_inference_above_minimum_instances_is_priced_for_its_own_id() {
    // Removes instances - 1 = 2: 168 hours * 2 * 1_000 = 336_000.
    let priced = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(5), 168, 3),
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert_eq!(
        priced,
        Classification::Priced {
            period_savings_micros: 336_000
        }
    );
}

#[test]
fn oversized_invocation_ceiling_and_savings_floor_are_independent() {
    // 10 invocations/minute is the signal ceiling; 336,000 USD micros is
    // the independent minimum savings floor.
    let at_invocation_ceiling = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(MAX_OVERSIZED_INVOCATIONS), 168, 3),
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert_eq!(
        at_invocation_ceiling,
        Classification::Priced {
            period_savings_micros: 336_000
        }
    );
    let below_savings_floor = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(MAX_OVERSIZED_INVOCATIONS), 168, 3),
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD + 1,
    );
    assert_eq!(below_savings_floor, Classification::BelowThreshold);
    let above = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(MAX_OVERSIZED_INVOCATIONS + 1), 168, 3),
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert_eq!(above, Classification::NotEligible);
}

#[test]
fn oversized_caller_cannot_lower_authoritative_savings_floor() {
    // Delta is 168 * (3 - 1) * 999 = 335_664 USD micros. A caller
    // threshold of 1 must not bypass the policy floor of 336_000.
    let result = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(MAX_OVERSIZED_INVOCATIONS), 168, 3),
        RateQuote::unbound(Some(999)),
        1,
    );
    assert_eq!(result, Classification::BelowThreshold);
}

#[test]
fn oversized_inference_single_instance_is_not_eligible() {
    let single = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(5), 168, 1),
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert_eq!(single, Classification::NotEligible);
}

// ---------------------------------------------------------------------
// ID isolation
// ---------------------------------------------------------------------
#[test]
fn each_check_only_answers_its_own_signal() {
    // Zero invocations belong exclusively to the idle ID. Nonzero low
    // invocation belongs exclusively to the oversized ID.
    let idle = evidence(Some(0), 168, 2);
    assert!(matches!(
        classify(
            CheckId::IdleEndpoint,
            &idle,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD
        ),
        Classification::Priced { .. }
    ));
    assert!(matches!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &idle,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD
        ),
        Classification::NotEligible
    ));
    let live = evidence(Some(5), 168, 3);
    assert!(matches!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &live,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD
        ),
        Classification::Priced { .. }
    ));
    assert!(matches!(
        classify(
            CheckId::IdleEndpoint,
            &live,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD
        ),
        Classification::NotEligible
    ));
}

#[test]
fn zero_traffic_cannot_be_counted_under_both_ml_ids() {
    let zero = evidence(Some(0), 168, 2);
    let rate = RateQuote::unbound(Some(2_000));
    assert_eq!(
        classify(CheckId::IdleEndpoint, &zero, rate, IDLE_THRESHOLD),
        Classification::Priced {
            period_savings_micros: 672_000,
        },
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &zero,
            rate,
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::NotEligible,
    );

    // Nonzero low invocation remains a distinct positive oversized signal.
    let low = evidence(Some(5), 168, 2);
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &low,
            rate,
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::Priced {
            period_savings_micros: 336_000,
        },
    );
}

// ---------------------------------------------------------------------
// Adverse: required field / interval / dependency removed
// ---------------------------------------------------------------------
#[test]
fn removing_a_required_field_yields_not_assessed_and_no_savings() {
    let base = evidence(Some(0), 168, 2);
    let oversized = evidence(Some(5), 168, 3);
    for field in [
        "deployed_digest",
        "period",
        "source",
        "invocations",
        "lookback",
        "instance_hours",
        "instances",
        "instance_type",
        "instance_line",
        "dependency_scope",
    ] {
        let removed = with_field_removed(base, field);
        let result = classify(
            CheckId::IdleEndpoint,
            &removed,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD,
        );
        assert!(
            matches!(result, Classification::NotAssessed(_)),
            "expected not-assessed after removing {field}, got {result:?}"
        );
        // Never a zero or negative priced claim from missing evidence.
        assert!(
            !matches!(result, Classification::Priced { period_savings_micros } if period_savings_micros <= 0)
        );
        let oversized_result = classify(
            CheckId::OversizedInferenceMinimum,
            &with_field_removed(oversized, field),
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        );
        assert!(
            matches!(oversized_result, Classification::NotAssessed(_)),
            "expected oversized not-assessed after removing {field}, got {oversized_result:?}"
        );
    }
}

#[test]
fn oversized_requires_instance_line_and_dependency_scope() {
    let base = evidence(Some(5), 168, 3);
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &base,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::Priced {
            period_savings_micros: 336_000
        },
    );
    let missing_line = EndpointEvidence {
        instance_line_observed: false,
        ..base
    };
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &missing_line,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingInstanceLine),
    );
    let missing_scope = EndpointEvidence {
        dependency_scope: None,
        ..base
    };
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &missing_scope,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingDependencyScope),
    );
}

#[test]
fn removing_the_observation_interval_fails_both_ids() {
    let idle = with_field_removed(evidence(Some(0), 168, 2), "lookback");
    let oversized = with_field_removed(evidence(Some(5), 168, 3), "lookback");
    assert!(matches!(
        classify(
            CheckId::IdleEndpoint,
            &idle,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD
        ),
        Classification::NotAssessed(_)
    ));
    assert!(matches!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD
        ),
        Classification::NotAssessed(_)
    ));
}

#[test]
fn unobserved_instance_line_is_not_assessed() {
    let mut missing_line = evidence(Some(0), 168, 2);
    missing_line.instance_line_observed = false;
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &missing_line,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingInstanceLine)
    );
}

#[test]
fn instance_hours_cannot_exceed_the_observation_interval() {
    let over_window = evidence(Some(0), 169, 2);
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &over_window,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::InvalidQuantity),
    );
    let exact_window = evidence(Some(0), 168, 2);
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &exact_window,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD,
        ),
        Classification::Priced {
            period_savings_micros: 336_000
        },
    );
    let oversized_over_window = evidence(Some(5), 169, 3);
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized_over_window,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::InvalidQuantity),
    );
}

#[test]
fn unresolvable_rate_is_not_assessed_not_zero() {
    let result = classify(
        CheckId::IdleEndpoint,
        &evidence(Some(0), 168, 2),
        RateQuote::unbound(None),
        IDLE_THRESHOLD,
    );
    assert!(matches!(
        result,
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingOnDemandRate)
    ));
}

#[test]
fn missing_kind_is_not_assessed_with_specific_reason() {
    let missing_kind = with_field_removed(evidence(Some(0), 168, 2), "kind");
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &missing_kind,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingKind)
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &missing_kind,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD,
        ),
        Classification::NotAssessed(super::decision::NotAssessedReason::MissingKind)
    );
}

#[test]
fn wrong_kind_is_not_eligible_not_assessed() {
    let mut wrong_kind = evidence(Some(0), 168, 2);
    wrong_kind.kind = "AWS::EC2::Instance";
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &wrong_kind,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD
        ),
        Classification::NotEligible
    );
}

#[test]
fn negative_quantities_are_invalid_not_priced() {
    let mut negative = evidence(Some(0), -1, 2);
    negative.lookback_minutes = Some(LOOKBACK);
    let result = classify(
        CheckId::IdleEndpoint,
        &negative,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert!(matches!(
        result,
        Classification::NotAssessed(super::decision::NotAssessedReason::InvalidQuantity)
    ));
}

#[test]
fn observation_interval_below_minimum_is_not_assessed_for_both_checks() {
    let short_idle = EndpointEvidence {
        lookback_minutes: Some(MIN_LOOKBACK_MINUTES - 1),
        ..evidence(Some(0), 168, 2)
    };
    let idle = classify(
        CheckId::IdleEndpoint,
        &short_idle,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert_eq!(
        idle,
        Classification::NotAssessed(super::decision::NotAssessedReason::InsufficientLookback)
    );
    let short_oversized = EndpointEvidence {
        lookback_minutes: Some(MIN_LOOKBACK_MINUTES - 1),
        ..evidence(Some(5), 168, 3)
    };
    let oversized = classify(
        CheckId::OversizedInferenceMinimum,
        &short_oversized,
        RateQuote::unbound(Some(RATE)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert_eq!(
        oversized,
        Classification::NotAssessed(super::decision::NotAssessedReason::InsufficientLookback)
    );
    assert_eq!(
        LOOKBACK, MIN_LOOKBACK_MINUTES,
        "fixture interval must match the enforced minimum"
    );
}

// ---------------------------------------------------------------------
// Protection / retention blocks cleanup guidance
// ---------------------------------------------------------------------
#[test]
fn protection_blocks_cleanup_guidance_for_both_ids() {
    let mut protected_idle = evidence(Some(0), 168, 2);
    protected_idle.protection_blocks_cleanup = true;
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &protected_idle,
            RateQuote::unbound(Some(RATE)),
            IDLE_THRESHOLD
        ),
        Classification::NotEligible
    );
    let mut protected_oversized = evidence(Some(5), 168, 3);
    protected_oversized.protection_blocks_cleanup = true;
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &protected_oversized,
            RateQuote::unbound(Some(RATE)),
            OVERSIZE_MIN_THRESHOLD
        ),
        Classification::NotEligible
    );
}

// ---------------------------------------------------------------------
// Threshold boundary, exact either side
// ---------------------------------------------------------------------
#[test]
fn savings_boundary_exact_either_side() {
    let below = threshold_classification(IDLE_THRESHOLD - 1, IDLE_THRESHOLD);
    assert_eq!(below, Classification::BelowThreshold);
    let at = threshold_classification(IDLE_THRESHOLD, IDLE_THRESHOLD);
    assert_eq!(
        at,
        Classification::Priced {
            period_savings_micros: IDLE_THRESHOLD
        }
    );
    let negative = threshold_classification(0, IDLE_THRESHOLD);
    assert_eq!(negative, Classification::BelowThreshold);
}

// ---------------------------------------------------------------------
// Rejected case immediately after a valid case: no stale success
// ---------------------------------------------------------------------
#[test]
fn rejected_case_after_valid_case_yields_no_stale_success() {
    let valid = evidence(Some(0), 168, 2);
    let priced = classify(
        CheckId::IdleEndpoint,
        &valid,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert!(matches!(priced, Classification::Priced { .. }));
    // Same subject, evidence removed right after the accepted case.
    let degraded = with_field_removed(valid, "instance_hours");
    let after = classify(
        CheckId::IdleEndpoint,
        &degraded,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert!(matches!(after, Classification::NotAssessed(_)));
    // Re-running the accepted case reproduces the same observable result.
    let repeat = classify(
        CheckId::IdleEndpoint,
        &valid,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert_eq!(repeat, priced);
}

// ---------------------------------------------------------------------
// Duplicate evidence: one item per subject and ID
// ---------------------------------------------------------------------
#[test]
fn repeated_classify_of_the_same_subject_is_deterministic() {
    let subject = evidence(Some(0), 168, 2);
    let first = classify(
        CheckId::IdleEndpoint,
        &subject,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    let second = classify(
        CheckId::IdleEndpoint,
        &subject,
        RateQuote::unbound(Some(RATE)),
        IDLE_THRESHOLD,
    );
    assert_eq!(first, second);
}

// ---------------------------------------------------------------------
// Overflow safety
// ---------------------------------------------------------------------
#[test]
fn overflowing_savings_is_not_assessed() {
    // The maximum lookback makes these hours valid; the first product overflows.
    let mut huge = evidence(Some(0), i128::MAX / 60, u64::MAX);
    huge.lookback_minutes = Some(i128::MAX);
    let result = classify(
        CheckId::IdleEndpoint,
        &huge,
        RateQuote::unbound(Some(1)),
        IDLE_THRESHOLD,
    );
    assert!(matches!(
        result,
        Classification::NotAssessed(super::decision::NotAssessedReason::ArithmeticOverflow)
    ));
}

#[test]
fn overflowing_rate_product_is_not_assessed_for_idle() {
    let result = classify(
        CheckId::IdleEndpoint,
        &evidence(Some(0), 2, 1),
        RateQuote::unbound(Some(i128::MAX)),
        IDLE_THRESHOLD,
    );
    assert!(matches!(
        result,
        Classification::NotAssessed(super::decision::NotAssessedReason::ArithmeticOverflow)
    ));
}

#[test]
fn overflowing_rate_product_after_instance_reduction_is_not_assessed() {
    let result = classify(
        CheckId::OversizedInferenceMinimum,
        &evidence(Some(5), 2, 2),
        RateQuote::unbound(Some(i128::MAX)),
        OVERSIZE_MIN_THRESHOLD,
    );
    assert!(matches!(
        result,
        Classification::NotAssessed(super::decision::NotAssessedReason::ArithmeticOverflow)
    ));
}
