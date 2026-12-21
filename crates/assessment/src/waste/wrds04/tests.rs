use super::{
    CheckId, Classification, IOPS_HEADROOM_THRESHOLD, NotAssessedReason,
    OVERSIZED_MINIMUM_THRESHOLD, PolicySlot, SavingsRate, WorkloadEvidence, WorkloadKind, classify,
    policy_rule_for, threshold_for,
};

// Every test drives the one real production classifier; the Verus proof
// harness in specs/verus/proofAiwrds04.rs proves the same symbols, so these
// are regression guards rather than a parallel model.

const RATE: i128 = 1_500_000;

fn resolved() -> SavingsRate {
    SavingsRate::unbound(Some(RATE))
}

fn missing() -> SavingsRate {
    SavingsRate::unbound(None)
}

fn evidence(
    kind: WorkloadKind,
    observed: Option<i128>,
    lookback: Option<i128>,
    configured: Option<i128>,
    protected: bool,
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: kind,
        observed_utilization: observed,
        lookback_hours: lookback,
        configured_capacity: configured,
        protected_duty: protected,
        deployed_resource_digest: Some([7; 32]),
        #[cfg(not(inventory_verus))]
        observation_evidence_reference: None,
        #[cfg(not(inventory_verus))]
        observed_at_ms: None,
    }
}

const SERVERLESS: WorkloadKind = WorkloadKind::ServerlessCluster;
const PROVISIONED: WorkloadKind = WorkloadKind::ProvisionedInstance;

const LOOKBACK: i128 = 744;

// ---------------------------------------------------------------------
// Oversized serverless minimum
// ---------------------------------------------------------------------
#[test]
fn serverless_happy_path_is_priced() {
    // Configured minimum 64 ACU, threshold-adjusted usage 8 ACU:
    // reducible headroom is 56 units at RATE micros each.
    let e = evidence(SERVERLESS, Some(4), Some(LOOKBACK), Some(64), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::Priced {
            excess_units: 56,
            monthly_savings: 56 * RATE
        }
    );
}

#[test]
fn serverless_exactly_at_threshold_is_not_priced() {
    // Capacity exactly equals threshold-adjusted usage, so no headroom exists.
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(4), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::BelowThreshold { headroom_units: 0 }
    );
}

#[test]
fn serverless_one_above_threshold_is_priced() {
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(5), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::Priced {
            excess_units: 1,
            monthly_savings: RATE
        }
    );
}

#[test]
fn serverless_just_above_threshold_is_not_savings() {
    let e = evidence(SERVERLESS, Some(3), Some(LOOKBACK), Some(2), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::BelowThreshold { headroom_units: -4 }
    );
}

#[test]
fn serverless_wrong_kind_is_not_eligible() {
    let e = evidence(PROVISIONED, Some(8), Some(LOOKBACK), Some(2), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotEligible
    );
}

#[test]
fn serverless_protected_duty_is_protected() {
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(8), true);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::Protected
    );
}

#[test]
fn serverless_missing_observed_is_not_assessed_not_zero() {
    let e = evidence(SERVERLESS, None, Some(LOOKBACK), Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingUtilization)
    );
}

#[test]
fn serverless_missing_lookback_is_not_assessed() {
    let e = evidence(SERVERLESS, Some(2), None, Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn serverless_missing_configured_is_not_assessed() {
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), None, false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)
    );
}

#[test]
fn serverless_missing_rate_is_not_assessed() {
    let e = evidence(SERVERLESS, Some(4), Some(LOOKBACK), Some(64), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            missing(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)
    );
}

#[test]
fn serverless_missing_identity_is_not_assessed() {
    let mut e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(8), false);
    e.deployed_resource_digest = None;
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
}

// ---------------------------------------------------------------------
// Provisioned IOPS headroom
// ---------------------------------------------------------------------
#[test]
fn iops_happy_path_is_priced() {
    // Provisioned 64 IOPS and 4 observed IOPS: 56 units are reducible.
    let e = evidence(PROVISIONED, Some(4), Some(LOOKBACK), Some(64), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::Priced {
            excess_units: 56,
            monthly_savings: 56 * RATE
        }
    );
}

#[test]
fn iops_exactly_at_threshold_is_boundary_not_priced() {
    let e = evidence(PROVISIONED, Some(2), Some(LOOKBACK), Some(4), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::BelowThreshold { headroom_units: 0 }
    );
}

#[test]
fn iops_just_below_threshold_is_below() {
    let e = evidence(PROVISIONED, Some(3), Some(LOOKBACK), Some(4), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::BelowThreshold { headroom_units: -2 }
    );
}

#[test]
fn iops_wrong_kind_is_not_eligible() {
    let e = evidence(SERVERLESS, Some(12_000), Some(LOOKBACK), Some(4_000), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotEligible
    );
}

#[test]
fn iops_protected_duty_is_protected() {
    let e = evidence(PROVISIONED, Some(4), Some(LOOKBACK), Some(64), true);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::Protected
    );
}

#[test]
fn iops_missing_observed_is_not_assessed() {
    let e = evidence(PROVISIONED, None, Some(LOOKBACK), Some(4_000), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingUtilization)
    );
}

#[test]
fn iops_missing_configured_is_not_assessed() {
    let e = evidence(PROVISIONED, Some(0), Some(LOOKBACK), None, false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)
    );
}

#[test]
fn iops_missing_rate_is_not_assessed() {
    let e = evidence(PROVISIONED, Some(4), Some(LOOKBACK), Some(64), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            missing(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)
    );
}

// ---------------------------------------------------------------------
// Quantity validity and bounds (both checks)
// ---------------------------------------------------------------------
#[test]
fn negative_observed_is_invalid_quantity() {
    let e = evidence(SERVERLESS, Some(-5), Some(LOOKBACK), Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_configured_is_invalid_quantity() {
    let e = evidence(PROVISIONED, Some(100), Some(LOOKBACK), Some(-1), false);
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e,
            resolved(),
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_lookback_is_invalid_quantity() {
    let e = evidence(SERVERLESS, Some(2), Some(-1), Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn zero_configured_capacity_is_invalid() {
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(0), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn zero_lookback_is_invalid_not_zero_division() {
    let e = evidence(SERVERLESS, Some(2), Some(0), Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn large_observed_utilization_is_classified_without_invented_capacity_bound() {
    for (kind, check, threshold) in [
        (
            SERVERLESS,
            CheckId::OversizedServerlessMinimum,
            OVERSIZED_MINIMUM_THRESHOLD,
        ),
        (
            PROVISIONED,
            CheckId::ProvisionedIopsHeadroom,
            IOPS_HEADROOM_THRESHOLD,
        ),
    ] {
        let e = evidence(kind, Some(1_000_000), Some(LOOKBACK), Some(8), false);
        assert_eq!(
            classify(check, e, resolved(), threshold),
            Classification::BelowThreshold {
                headroom_units: -1_999_992
            }
        );
    }
}

#[test]
fn nonpositive_threshold_is_invalid() {
    let e = evidence(SERVERLESS, Some(2), Some(LOOKBACK), Some(8), false);
    assert_eq!(
        classify(CheckId::OversizedServerlessMinimum, e, resolved(), 0),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(CheckId::OversizedServerlessMinimum, e, resolved(), -2),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let big = i128::MAX;
    // Threshold-adjusted requirement overflows while computing capacity headroom.
    let e = evidence(SERVERLESS, Some(i128::MAX), Some(LOOKBACK), Some(8), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    // Excess is computable but savings overflow.
    let e2 = evidence(PROVISIONED, Some(1), Some(LOOKBACK), Some(big - 1), false);
    let rate = SavingsRate::unbound(Some(big));
    assert_eq!(
        classify(
            CheckId::ProvisionedIopsHeadroom,
            e2,
            rate,
            IOPS_HEADROOM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn negative_rate_is_unbound_never_negative_savings() {
    let e = evidence(SERVERLESS, Some(0), Some(LOOKBACK), Some(2), false);
    let rate = SavingsRate::unbound(Some(-RATE));
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            e,
            rate,
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)
    );
}

#[test]
fn recovery_after_adverse_evidence() {
    // A repeated request after a not-assessed observation recovers with the
    // same valid evidence — classification is a pure function of inputs.
    let adverse = evidence(SERVERLESS, None, Some(LOOKBACK), Some(64), false);
    assert!(matches!(
        classify(
            CheckId::OversizedServerlessMinimum,
            adverse,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::NotAssessed(_)
    ));
    let valid = evidence(SERVERLESS, Some(4), Some(LOOKBACK), Some(64), false);
    assert_eq!(
        classify(
            CheckId::OversizedServerlessMinimum,
            valid,
            resolved(),
            OVERSIZED_MINIMUM_THRESHOLD
        ),
        Classification::Priced {
            excess_units: 56,
            monthly_savings: 56 * RATE
        }
    );
}

// ---------------------------------------------------------------------
// Policy table and stability
// ---------------------------------------------------------------------
#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::OversizedServerlessMinimum.as_str(),
        "wrds04.oversized_serverless_minimum"
    );
    assert_eq!(
        CheckId::OversizedServerlessMinimum.finding_rule_id(),
        b"wrds04.oversized_serverless_minimum"
    );
    assert_eq!(
        CheckId::ProvisionedIopsHeadroom.as_str(),
        "wrds04.provisioned_iops_headroom"
    );
    assert_eq!(
        CheckId::ProvisionedIopsHeadroom.finding_rule_id(),
        b"wrds04.provisioned_iops_headroom"
    );
    assert_eq!(
        CheckId::OversizedServerlessMinimum.finding_rule_id(),
        CheckId::OversizedServerlessMinimum.as_str().as_bytes()
    );
    assert_eq!(
        CheckId::ProvisionedIopsHeadroom.finding_rule_id(),
        CheckId::ProvisionedIopsHeadroom.as_str().as_bytes()
    );
    assert_eq!(
        CheckId::ProvisionedIopsHeadroom.as_str(),
        "wrds04.provisioned_iops_headroom"
    );
}

#[test]
fn policy_table_covers_both_checks() {
    for check in [
        CheckId::OversizedServerlessMinimum,
        CheckId::ProvisionedIopsHeadroom,
    ] {
        let slot = check.slot();
        let rule = policy_rule_for(check);
        assert_eq!(rule.slot, slot);
        assert_eq!(rule.check, slot.check());
        assert_eq!(rule.check, check);
        assert_eq!(threshold_for(check), rule.threshold);
        assert!(rule.threshold > 0);
        assert_eq!(rule.lookback_hours, LOOKBACK);
        assert!(!rule.aws_source.is_empty());
        assert!(rule.aws_source.contains("rds:DescribeDB"));
        assert!(rule.aws_source.contains("cloudwatch:GetMetricData"));
        assert!(!rule.units.is_empty());
        assert!(!rule.signal.is_empty());
        assert!(!rule.remediation.is_empty());
        assert!(!rule.exclusion.is_empty());
    }
    assert_eq!(
        policy_rule_for(CheckId::OversizedServerlessMinimum).eligible_kind,
        "AWS::RDS::DBCluster"
    );
    assert_eq!(
        policy_rule_for(CheckId::ProvisionedIopsHeadroom).eligible_kind,
        "AWS::RDS::DBInstance"
    );
    assert_eq!(
        WorkloadKind::ServerlessCluster.indexed(),
        "AWS::RDS::DBCluster"
    );
    assert_eq!(
        WorkloadKind::ProvisionedInstance.indexed(),
        "AWS::RDS::DBInstance"
    );
    assert_eq!(
        policy_rule_for(CheckId::OversizedServerlessMinimum).units,
        "ACU-Hr"
    );
    assert_eq!(
        policy_rule_for(CheckId::ProvisionedIopsHeadroom).units,
        "IOPS-Mo"
    );
}

#[test]
fn thresholds_match_policy_names() {
    assert_eq!(
        PolicySlot::ServerlessMinimum.check().as_str(),
        CheckId::OversizedServerlessMinimum.as_str()
    );
    assert_eq!(
        PolicySlot::ProvisionedIops.check().as_str(),
        CheckId::ProvisionedIopsHeadroom.as_str()
    );
    assert_eq!(
        PolicySlot::ServerlessMinimum.threshold(),
        OVERSIZED_MINIMUM_THRESHOLD
    );
    assert_eq!(
        PolicySlot::ProvisionedIops.threshold(),
        IOPS_HEADROOM_THRESHOLD
    );
    assert_eq!(PolicySlot::ServerlessMinimum.threshold(), 2);
    assert_eq!(PolicySlot::ProvisionedIops.threshold(), 2);
    assert_eq!(
        policy_rule_for(PolicySlot::ServerlessMinimum.check()).threshold,
        PolicySlot::ServerlessMinimum.threshold()
    );
    assert_eq!(
        policy_rule_for(PolicySlot::ProvisionedIops.check()).threshold,
        PolicySlot::ProvisionedIops.threshold()
    );
    assert_eq!(threshold_for(CheckId::OversizedServerlessMinimum), 2);
    assert_eq!(threshold_for(CheckId::ProvisionedIopsHeadroom), 2);
}
