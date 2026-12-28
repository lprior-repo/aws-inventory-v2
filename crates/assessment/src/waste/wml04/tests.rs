use super::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadEvidence, WorkloadKind,
    classify, threshold_classification,
};

const THRESHOLD: i128 = 100;
const RATE: i128 = 10_000;

#[test]
fn policy_table_is_complete_and_keeps_ids_separate() {
    use super::{POLICY_TABLE, PolicyDescriptor};

    let expected: [(CheckId, WorkloadKind); 2] = [
        (CheckId::GpuInferenceHeadroom, WorkloadKind::GpuInference),
        (CheckId::IdleAsyncEndpoint, WorkloadKind::AsyncEndpoint),
    ];
    assert_eq!(POLICY_TABLE.len(), expected.len());
    for (descriptor, (id, kind)) in POLICY_TABLE.iter().zip(expected) {
        let _: &PolicyDescriptor = descriptor;
        assert_eq!(descriptor.id, id);
        assert_eq!(descriptor.eligible_kind, kind);
        assert!(!descriptor.aws_source.is_empty());
        assert!(!descriptor.units.is_empty());
        assert!(!descriptor.signal.is_empty());
        assert!(!descriptor.threshold.is_empty());
        assert!(!descriptor.lookback.is_empty());
        assert!(!descriptor.exclusions.is_empty());
        assert!(!descriptor.remediation.is_empty());
    }
    assert_ne!(POLICY_TABLE[0].id.as_str(), POLICY_TABLE[1].id.as_str());
}

fn resolved() -> OnDemandRate {
    OnDemandRate::unbound(Some(RATE))
}

fn missing() -> OnDemandRate {
    OnDemandRate::unbound(None)
}

fn evidence(
    kind: WorkloadKind,
    invocations: Option<i128>,
    lookback: Option<i128>,
    gpu_observed: bool,
    peak: Option<i128>,
    min: Option<i128>,
    endpoint_observed: bool,
    endpoint_hours: Option<i128>,
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: kind,
        observed_invocations: invocations,
        lookback_hours: lookback,
        gpu_utilization_observed: gpu_observed,
        peak_gpu_utilization_percent: peak,
        min_gpu_utilization_percent: min,
        endpoint_invocations_observed: endpoint_observed,
        endpoint_hours,
        retention_protection: false,
        instance_type_digest: Some(*blake3::hash(b"ml.g5.xlarge").as_bytes()),
        deployed_resource_digest: Some([7; 32]),
    }
}

fn gpu_evidence(invocations: i128, lookback: i128, peak: i128, min: i128) -> WorkloadEvidence {
    evidence(
        WorkloadKind::GpuInference,
        Some(invocations),
        Some(lookback),
        true,
        Some(peak),
        Some(min),
        false,
        None,
    )
}

fn endpoint_evidence(hours: i128, lookback: i128) -> WorkloadEvidence {
    evidence(
        WorkloadKind::AsyncEndpoint,
        Some(0),
        Some(lookback),
        false,
        None,
        None,
        true,
        Some(hours),
    )
}

#[test]
fn gpu_happy_path() {
    let e = gpu_evidence(500, 744, 30, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 223
        }
    );
}

#[test]
fn gpu_exactly_at_threshold_is_priced() {
    let e = gpu_evidence(1_000, 100, 100, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn gpu_just_below_threshold_is_below() {
    let e = gpu_evidence(1_000, 100, 99, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 99 }
    );
}

#[test]
fn gpu_healthy_utilization_is_below_threshold() {
    let e = gpu_evidence(50_000, 744, 90, 85);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 37 }
    );
}

#[test]
fn gpu_wrong_kind_is_not_eligible() {
    let e = gpu_evidence(1_000, 100, 100, 0);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn gpu_missing_invocations_is_not_assessed() {
    let e = evidence(
        WorkloadKind::GpuInference,
        None,
        Some(744),
        true,
        Some(90),
        Some(0),
        false,
        None,
    );
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    );
}

#[test]
fn gpu_missing_lookback_is_not_assessed() {
    let e = evidence(
        WorkloadKind::GpuInference,
        Some(1_000),
        None,
        true,
        Some(90),
        Some(0),
        false,
        None,
    );
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn gpu_negative_invocations_precede_missing_lookback() {
    let e = evidence(
        WorkloadKind::GpuInference,
        Some(-1),
        None,
        true,
        Some(90),
        Some(0),
        false,
        None,
    );
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn gpu_utilization_flag_without_values_is_not_assessed() {
    let e = evidence(
        WorkloadKind::GpuInference,
        Some(1_000),
        Some(744),
        true,
        None,
        None,
        false,
        None,
    );
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)
    );
}

#[test]
fn gpu_missing_utilization_observations_is_not_assessed() {
    let e = evidence(
        WorkloadKind::GpuInference,
        Some(1_000),
        Some(744),
        false,
        None,
        None,
        false,
        None,
    );
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)
    );
}

#[test]
fn gpu_min_exceeding_peak_is_invalid() {
    let e = gpu_evidence(1_000, 744, 10, 90);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn gpu_negative_utilization_is_invalid() {
    let e = gpu_evidence(1_000, 744, -1, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn gpu_missing_instance_type_is_not_assessed() {
    let mut e = gpu_evidence(1_000, 744, 90, 0);
    e.instance_type_digest = None;
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
    );
}

#[test]
fn gpu_missing_rate_is_not_assessed() {
    let e = gpu_evidence(1_000, 744, 90, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)
    );
}

#[test]
fn gpu_zero_lookback_yields_zero_delta() {
    let e = gpu_evidence(0, 0, 90, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn gpu_overflow_is_bounded_not_panicked() {
    let e = gpu_evidence(0, i128::MAX, i128::MAX, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn endpoint_happy_path() {
    assert_eq!(
        classify(
            CheckId::IdleAsyncEndpoint,
            endpoint_evidence(100, 744),
            resolved(),
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 100
        },
    );
    let unknown_invocations = WorkloadEvidence {
        observed_invocations: None,
        ..endpoint_evidence(20, 744)
    };
    assert_eq!(
        classify(
            CheckId::IdleAsyncEndpoint,
            unknown_invocations,
            resolved(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingInvocations),
    );
    let active = evidence(
        WorkloadKind::AsyncEndpoint,
        Some(1),
        Some(744),
        false,
        None,
        None,
        true,
        Some(20),
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, active, resolved(), THRESHOLD),
        Classification::NotEligible
    );
    let e = endpoint_evidence(20, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 20 }
    );
}

#[test]
fn endpoint_exactly_at_threshold_is_priced() {
    let e = endpoint_evidence(100, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn endpoint_just_below_threshold_is_below() {
    let e = endpoint_evidence(99, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 99 }
    );
}

#[test]
fn endpoint_wrong_kind_is_not_eligible() {
    let e = endpoint_evidence(100, 744);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn negative_invocation_count_is_invalid_not_active_or_idle() {
    let e = WorkloadEvidence {
        observed_invocations: Some(-1),
        ..endpoint_evidence(100, 744)
    };
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn positive_invocations_without_observation_scope_are_unknown() {
    let e = WorkloadEvidence {
        endpoint_invocations_observed: false,
        observed_invocations: Some(1),
        ..endpoint_evidence(100, 744)
    };
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation)
    );
}

#[test]
fn endpoint_invocations_are_counts_not_hours() {
    let e = endpoint_evidence(100, 744);
    let evidence = WorkloadEvidence {
        observed_invocations: Some(10_000_000),
        ..e
    };
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, evidence, resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn endpoint_missing_invocation_observation_is_not_assessed() {
    let e = evidence(
        WorkloadKind::AsyncEndpoint,
        Some(0),
        Some(744),
        false,
        None,
        None,
        false,
        Some(20),
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation)
    );
}

#[test]
fn endpoint_pure_hygiene_does_not_require_ec2_instance_identity() {
    let e = WorkloadEvidence {
        instance_type_digest: None,
        ..endpoint_evidence(100, 744)
    };
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn endpoint_missing_invocations_is_unknown_before_observation_scope() {
    let e = evidence(
        WorkloadKind::AsyncEndpoint,
        None,
        Some(744),
        false,
        None,
        None,
        true,
        Some(20),
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    );
}

#[test]
fn endpoint_missing_hours_is_not_assessed_not_zero() {
    let e = evidence(
        WorkloadKind::AsyncEndpoint,
        Some(0),
        Some(744),
        false,
        None,
        None,
        true,
        None,
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingEndpointHours),
    );
}

#[test]
fn endpoint_missing_observation_scope_is_not_assessed() {
    let e = evidence(
        WorkloadKind::AsyncEndpoint,
        Some(0),
        Some(744),
        false,
        None,
        None,
        false,
        Some(20),
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingEndpointObservation)
    );
}

#[test]
fn endpoint_missing_lookback_is_not_assessed() {
    let e = evidence(
        WorkloadKind::AsyncEndpoint,
        Some(0),
        None,
        false,
        None,
        None,
        true,
        Some(20),
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn endpoint_hours_cannot_exceed_lookback() {
    let e = endpoint_evidence(745, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn endpoint_negative_hours_is_invalid() {
    let e = endpoint_evidence(-1, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn endpoint_missing_instance_type_does_not_change_missing_rate_result() {
    let e = WorkloadEvidence {
        instance_type_digest: None,
        ..endpoint_evidence(100, 744)
    };
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)
    );
}

#[test]
fn endpoint_missing_rate_is_not_assessed() {
    let e = endpoint_evidence(100, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)
    );
}

#[test]
fn endpoint_retention_protection_blocks_cleanup_guidance() {
    let mut e = endpoint_evidence(100, 744);
    e.retention_protection = true;
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn endpoint_zero_hours_is_below_threshold() {
    let e = endpoint_evidence(0, 744);
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn endpoint_overflow_is_bounded_not_panicked() {
    let e = endpoint_evidence(i128::MAX, i128::MAX);
    let rate = OnDemandRate::unbound(Some(i128::MAX));
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, e, rate, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn sub_micro_rate_is_priced_with_one_final_floor() {
    let e = endpoint_evidence(100, 744);
    assert_eq!(
        classify(
            CheckId::IdleAsyncEndpoint,
            e,
            OnDemandRate::unbound(Some(9_999)),
            THRESHOLD,
        ),
        Classification::BelowThreshold { delta: 99 }
    );
    let gpu = gpu_evidence(1, 100, 100, 0);
    assert_eq!(
        classify(
            CheckId::GpuInferenceHeadroom,
            gpu,
            OnDemandRate::unbound(Some(15_000)),
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 150
        }
    );
}

#[test]
fn missing_deployed_identity_is_not_assessed_for_both_ids() {
    let mut gpu = gpu_evidence(1_000, 744, 90, 0);
    gpu.deployed_resource_digest = None;
    let mut endpoint = endpoint_evidence(100, 744);
    endpoint.deployed_resource_digest = None;
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, gpu, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    assert_eq!(
        classify(CheckId::IdleAsyncEndpoint, endpoint, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::GpuInferenceHeadroom.as_str(),
        "wml04.gpu_inference_headroom"
    );
    assert_eq!(
        CheckId::IdleAsyncEndpoint.as_str(),
        "wml04.idle_async_endpoint"
    );
}

#[test]
fn threshold_decision_is_exclusive() {
    assert_eq!(
        threshold_classification(THRESHOLD, THRESHOLD),
        Classification::Priced {
            monthly_savings: THRESHOLD
        }
    );
    assert_eq!(
        threshold_classification(THRESHOLD - 1, THRESHOLD),
        Classification::BelowThreshold {
            delta: THRESHOLD - 1
        }
    );
    assert_eq!(
        threshold_classification(0, THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-1, THRESHOLD),
        Classification::BelowThreshold { delta: -1 }
    );
}

#[test]
fn gpu_overflow_before_division_is_not_assessed() {
    let e = gpu_evidence(0, i128::MAX / 100 + 1, 100, 0);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn validation_precedence_orders_identity_before_quantity_and_rate() {
    let mut e = gpu_evidence(-1, 744, 90, 0);
    e.deployed_resource_digest = None;
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );

    e.deployed_resource_digest = Some([7; 32]);
    assert_eq!(
        classify(CheckId::GpuInferenceHeadroom, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn threshold_classification_nonpositive_equality_is_not_priced() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-1, -1),
        Classification::BelowThreshold { delta: -1 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}
