use super::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadClass, WorkloadEvidence,
    classify, threshold_classification,
};

const THRESHOLD: i128 = 100;
const RATE: i128 = 10_000;

fn resolved() -> OnDemandRate {
    OnDemandRate::unbound(Some(RATE))
}

fn missing() -> OnDemandRate {
    OnDemandRate::unbound(None)
}

fn evidence(
    class: WorkloadClass,
    hours: Option<i128>,
    lookback: Option<i128>,
    window: Option<i128>,
    reservation_scope: Option<u64>,
    uncovered_scope: Option<u64>,
    line: bool,
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_class: class,
        observed_running_hours: hours,
        lookback_hours: lookback,
        scheduled_window_hours: window,
        reservation_scope,
        uncovered_scope,
        instance_type_digest: Some(*blake3::hash(b"m5.large").as_bytes()),
        on_demand_line_observed: line,
        deployed_resource_digest: Some([7; 32]),
    }
}

#[test]
fn unmatched_requires_running_hours_and_interval() {
    let missing_hours = evidence(
        WorkloadClass::Other,
        None,
        Some(744),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(
            CheckId::UnmatchedReservedInstance,
            missing_hours,
            resolved(),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
    );
    let missing_interval = evidence(
        WorkloadClass::Other,
        Some(100),
        None,
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(
            CheckId::UnmatchedReservedInstance,
            missing_interval,
            resolved(),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
    );
}

#[test]
fn missing_instance_type_is_not_assessed() {
    let mut e = evidence(
        WorkloadClass::NonProduction,
        Some(720),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    e.instance_type_digest = None;
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingInstanceType),
    );
}

#[test]
fn off_hours_happy_path() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(720),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 560
        }
    );
}

#[test]
fn off_hours_exactly_at_threshold_is_priced() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(260),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn off_hours_just_below_threshold_is_below() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(259),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 99 }
    );
}

#[test]
fn nonprod_tag_absent_is_not_eligible() {
    let e = evidence(
        WorkloadClass::Other,
        Some(720),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn missing_running_hours_is_not_assessed_not_zero() {
    let e = evidence(
        WorkloadClass::NonProduction,
        None,
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingRunningHours)
    );
}

#[test]
fn missing_window_hours_is_not_assessed() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(720),
        Some(744),
        None,
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingScheduledWindowHours)
    );
}

#[test]
fn missing_lookback_hours_is_not_assessed() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(100),
        None,
        Some(40),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn running_hours_cannot_exceed_lookback() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(745),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn scheduled_window_cannot_exceed_lookback() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(744),
        Some(744),
        Some(745),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn missing_rate_is_not_assessed() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(720),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)
    );
}

#[test]
fn negative_hours_is_invalid_quantity() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(-5),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_window_is_invalid_quantity() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(720),
        Some(744),
        Some(-1),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let big = i128::MAX;
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(big),
        Some(big),
        Some(0),
        None,
        None,
        false,
    );
    let rate = OnDemandRate::unbound(Some(big));
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, rate, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn zero_delta_is_below_threshold() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(160),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn nonpositive_threshold_never_flags_loss() {
    let e = evidence(
        WorkloadClass::NonProduction,
        Some(100),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, resolved(), 0),
        Classification::BelowThreshold { delta: -60 }
    );
}

#[test]
fn unmatched_happy_path() {
    let e = evidence(
        WorkloadClass::Other,
        Some(1),
        Some(1),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), 1),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn unmatched_fractional_rate_truncates_after_multiply() {
    let e = evidence(
        WorkloadClass::Other,
        Some(2),
        Some(2),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(
            CheckId::UnmatchedReservedInstance,
            e,
            OnDemandRate::unbound(Some(15_000)),
            THRESHOLD
        ),
        Classification::BelowThreshold { delta: 3 }
    );
}

#[test]
fn unmatched_sub_micro_rate_truncates_to_zero() {
    let e = evidence(
        WorkloadClass::Other,
        Some(1),
        Some(1),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(
            CheckId::UnmatchedReservedInstance,
            e,
            OnDemandRate::unbound(Some(9_999)),
            THRESHOLD
        ),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn unmatched_exactly_at_threshold_is_priced() {
    let e = evidence(
        WorkloadClass::Other,
        Some(100),
        Some(744),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: THRESHOLD
        }
    );
}

#[test]
fn unmatched_just_below_threshold_is_below() {
    let e = evidence(
        WorkloadClass::Other,
        Some(99),
        Some(744),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::BelowThreshold {
            delta: THRESHOLD - 1
        }
    );
}

#[test]
fn coverage_not_observed_is_not_assessed_not_uncovered() {
    let e = evidence(WorkloadClass::Other, None, None, None, Some(7), None, true);
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    );
}

#[test]
fn uncovered_evidence_must_match_reservation_scope() {
    let e = evidence(
        WorkloadClass::Other,
        None,
        None,
        None,
        Some(7),
        Some(8),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    );
}

#[test]
fn missing_reservation_scope_is_not_proof_of_noncoverage() {
    let e = evidence(WorkloadClass::Other, None, None, None, None, Some(7), true);
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    );
}

#[test]
fn on_demand_line_not_observed_is_not_assessed() {
    let e = evidence(
        WorkloadClass::Other,
        None,
        None,
        None,
        Some(7),
        Some(7),
        false,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandLine)
    );
}

#[test]
fn unmatched_missing_instance_type_is_not_assessed() {
    let mut e = evidence(
        WorkloadClass::Other,
        Some(100),
        Some(744),
        None,
        Some(7),
        Some(7),
        true,
    );
    e.instance_type_digest = None;
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingInstanceType),
    );
}

#[test]
fn unmatched_missing_rate_is_not_assessed() {
    let e = evidence(
        WorkloadClass::Other,
        Some(1),
        Some(1),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)
    );
}

#[test]
fn unmatched_negative_hours_is_invalid() {
    let e = evidence(
        WorkloadClass::Other,
        Some(-1),
        Some(744),
        None,
        Some(7),
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnmatchedReservedInstance, e, resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::OffHoursNonprodRuntime.as_str(),
        "wec207.off_hours_nonprod_runtime"
    );
    assert_eq!(
        CheckId::UnmatchedReservedInstance.as_str(),
        "wec207.unmatched_reserved_instance"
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
fn off_hours_negative_fractional_delta_truncates_toward_zero() {
    let below_one_micro = evidence(
        WorkloadClass::NonProduction,
        Some(100),
        Some(744),
        Some(101),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(
            CheckId::OffHoursNonprodRuntime,
            below_one_micro,
            OnDemandRate::unbound(Some(9_999)),
            0
        ),
        Classification::BelowThreshold { delta: 0 }
    );

    let one_micro_loss = evidence(
        WorkloadClass::NonProduction,
        Some(100),
        Some(744),
        Some(101),
        None,
        None,
        false,
    );
    assert_eq!(
        classify(
            CheckId::OffHoursNonprodRuntime,
            one_micro_loss,
            OnDemandRate::unbound(Some(15_999)),
            0
        ),
        Classification::BelowThreshold { delta: -1 }
    );
}

#[test]
fn validation_precedence_orders_identity_before_quantity_and_rate() {
    let mut e = evidence(
        WorkloadClass::NonProduction,
        Some(-1),
        Some(744),
        Some(160),
        None,
        None,
        false,
    );
    e.deployed_resource_digest = None;
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );

    e.deployed_resource_digest = Some([7; 32]);
    assert_eq!(
        classify(CheckId::OffHoursNonprodRuntime, e, missing(), THRESHOLD),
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
