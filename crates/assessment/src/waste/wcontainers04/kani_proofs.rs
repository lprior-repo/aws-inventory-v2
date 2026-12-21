//! Kani harnesses for wcontainers04: exact threshold either side, duplicate
//! evidence one item per subject and ID, and protection/retention blocking.

use super::{
    CheckId, Classification, ContainerEvidence, ContainerPolicy, ContainerRates, NotAssessedReason,
    Observation, ResourceKind, assess, classify, remediation, threshold_classification,
};

fn rates() -> ContainerRates {
    ContainerRates::resolved(2, 2)
}

fn cluster(hours: Option<i128>, protected: bool, retention: i128) -> ContainerEvidence {
    ContainerEvidence {
        resource_kind: ResourceKind::EksCluster,
        subject_id: 1,
        standard_support_ended_days_ago: Some(45),
        extended_support_hours: hours,
        last_task_days_ago: None,
        running_tasks: None,
        idle_vcpu_hours: None,
        deletion_protected: protected,
        retention_days: retention,
    }
}

fn profile(hours: Option<i128>, protected: bool, retention: i128) -> ContainerEvidence {
    ContainerEvidence {
        resource_kind: ResourceKind::FargateProfile,
        subject_id: 2,
        standard_support_ended_days_ago: None,
        extended_support_hours: None,
        last_task_days_ago: Some(200),
        running_tasks: Some(0),
        idle_vcpu_hours: hours,
        deletion_protected: protected,
        retention_days: retention,
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `cost > 0 && cost >= threshold`, so no threshold yields a zero/negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let cost: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(cost >= i128::MIN / 2 && cost <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    match threshold_classification(cost, threshold) {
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

/// Both IDs flag at exact threshold and do not one unit below.
#[kani::proof]
#[kani::unwind(8)]
fn both_ids_flag_at_threshold_and_not_below() {
    let q: i128 = kani::any();
    kani::assume(q >= 1 && q <= 1000);
    let policy = ContainerPolicy::default_policy();
    let cost = 2 * q;
    let at = classify(
        CheckId::ExtendedSupportPremium,
        cluster(Some(q), false, 0),
        policy,
        rates(),
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: cost
        }
    );
    let below = classify(
        CheckId::ExtendedSupportPremium,
        cluster(Some(q), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold: cost + 1,
            ..policy
        },
        rates(),
    );
    assert_eq!(
        below,
        Classification::BelowThreshold { monthly_cost: cost }
    );
    let at_f = classify(
        CheckId::IdleFargateProfile,
        profile(Some(q), false, 0),
        policy,
        rates(),
    );
    assert_eq!(
        at_f,
        Classification::Priced {
            monthly_savings: cost
        }
    );
    let below_f = classify(
        CheckId::IdleFargateProfile,
        profile(Some(q), false, 0),
        ContainerPolicy {
            idle_fargate_flag_threshold: cost + 1,
            ..policy
        },
        rates(),
    );
    assert_eq!(
        below_f,
        Classification::BelowThreshold { monthly_cost: cost }
    );
}

/// Duplicate evidence yields one item per (check, subject_id), no double count.
#[kani::proof]
#[kani::unwind(12)]
fn duplicate_evidence_one_item_per_subject_and_id() {
    let q: i128 = kani::any();
    kani::assume(q >= 0 && q <= 1000);
    let policy = ContainerPolicy::default_policy();
    let c = Observation {
        check: CheckId::ExtendedSupportPremium,
        evidence: cluster(Some(q), false, 0),
        policy,
        rates: rates(),
    };
    let p = Observation {
        check: CheckId::IdleFargateProfile,
        evidence: profile(Some(q), false, 0),
        policy,
        rates: rates(),
    };
    match assess(&[c, c, p, p]) {
        Ok(report) => {
            assert_eq!(report.items.len(), 2);
            assert_eq!(report.total_savings, 4 * q);
            assert_eq!(report.items[0].check, CheckId::ExtendedSupportPremium);
            assert_eq!(report.items[1].check, CheckId::IdleFargateProfile);
        }
        Err(_) => assert!(false),
    }
}

/// Protection or positive retention blocks cleanup; adjacent zero allows it,
/// negative retention is invalid.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_cleanup() {
    let days: i128 = kani::any();
    kani::assume(days >= -10 && days <= 10);
    let policy = ContainerPolicy::default_policy();
    let ev = cluster(Some(100), true, days.max(0));
    let c = classify(CheckId::ExtendedSupportPremium, ev, policy, rates());
    if days < 0 {
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    } else {
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
    }
    assert!(remediation(CheckId::ExtendedSupportPremium, ev).starts_with("blocked")
        || remediation(CheckId::ExtendedSupportPremium, ev).starts_with("invalid"));

    let zero = classify(
        CheckId::IdleFargateProfile,
        profile(Some(100), false, 0),
        policy,
        rates(),
    );
    assert_eq!(zero, Classification::Priced { monthly_savings: 200 });
    let held = classify(
        CheckId::IdleFargateProfile,
        profile(Some(100), false, 1),
        policy,
        rates(),
    );
    assert_eq!(
        held,
        Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
    );
}
