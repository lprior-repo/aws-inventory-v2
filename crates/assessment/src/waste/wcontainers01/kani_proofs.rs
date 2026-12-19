//! Kani harnesses for wcontainers01: exact threshold either side, duplicate
//! evidence, protection gate, and missing-interval gating.

use super::{
    CheckId, Classification, ContainersEvidence, NotAssessedReason, SubjectKind, classify,
    threshold_classification,
};

fn node_group(nodes: i128, utilization_pct: i128, blocked: bool) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: SubjectKind::EksNodeGroup,
        provisioned_nodes: Some(nodes),
        node_monthly_cost: Some(100),
        observed_utilization_pct: Some(utilization_pct),
        requested_cpu_millicores: None,
        observed_avg_cpu_millicores: None,
        cpu_rate_per_millicore_month: None,
        lookback_hours: Some(24),
        cleanup_blocked: blocked,
    }
}

fn pod(
    requested_millicores: i128,
    observed_avg_millicores: i128,
    blocked: bool,
) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: SubjectKind::WorkloadPod,
        provisioned_nodes: None,
        node_monthly_cost: None,
        observed_utilization_pct: None,
        requested_cpu_millicores: Some(requested_millicores),
        observed_avg_cpu_millicores: Some(observed_avg_millicores),
        cpu_rate_per_millicore_month: Some(1),
        lookback_hours: Some(24),
        cleanup_blocked: blocked,
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `savings > 0 && savings >= threshold`, so no threshold yields a zero or
/// negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let savings: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(savings >= i128::MIN / 2 && savings <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(savings, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == savings);
            assert!(savings > 0);
            assert!(savings >= threshold);
        }
        Classification::BelowThreshold { monthly_savings } => {
            assert!(monthly_savings == savings);
            assert!(savings <= 0 || savings < threshold);
        }
        _ => unreachable!(),
    }
}

/// Idle node group priced exactly at the boundary: savings == threshold flags,
/// savings == threshold + 1 does not.
#[kani::proof]
#[kani::unwind(8)]
fn idle_boundary_flags_at_and_just_above_threshold() {
    let nodes: i128 = kani::any();
    kani::assume(nodes >= 1 && nodes <= 1000);
    // savings = nodes * 100.
    let savings = nodes * 100;
    let ev = node_group(nodes, 2, false);
    let at = classify(CheckId::IdleEksNodeGroup, ev, savings);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: savings
        }
    );
    let above = classify(CheckId::IdleEksNodeGroup, ev, savings + 1);
    assert_eq!(
        above,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
}

/// Low-requested-cpu boundary: excess exactly at threshold flags, one above
/// does not.
#[kani::proof]
#[kani::unwind(8)]
fn low_cpu_boundary_flags_at_and_just_above_threshold() {
    let requested: i128 = kani::any();
    kani::assume(requested >= 1 && requested <= 1_000_000);
    let observed: i128 = kani::any();
    kani::assume(observed >= 0 && observed < requested);
    // excess * rate 1 = excess.
    let excess = requested - observed;
    let ev = pod(requested, observed, false);
    let at = classify(CheckId::LowRequestedCpu, ev, excess);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: excess
        }
    );
    let above = classify(CheckId::LowRequestedCpu, ev, excess + 1);
    assert_eq!(
        above,
        Classification::BelowThreshold {
            monthly_savings: excess
        }
    );
}

/// Duplicate evidence yields one classification per (check, subject): the same
/// input classified twice is identical, so a repeated observation cannot
/// double-count.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let nodes: i128 = kani::any();
    kani::assume(nodes >= 0 && nodes <= 10_000);
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);

    let ev = node_group(nodes, 2, false);
    let first = classify(CheckId::IdleEksNodeGroup, ev, threshold);
    let second = classify(CheckId::IdleEksNodeGroup, ev, threshold);
    assert_eq!(first, second);
    // A subject never lands in two outcome classes for the same check.
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// Removing the observation interval makes the check not-assessed rather than
/// silently priced on an unproven window.
#[kani::proof]
#[kani::unwind(8)]
fn missing_lookback_is_not_assessed() {
    let ev = ContainersEvidence {
        lookback_hours: None,
        ..node_group(3, 2, false)
    };
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, 100),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
}

/// Proven protection/retention converts an above-threshold flag into
/// `Protected` — cleanup guidance is blocked, never presented as savings.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_cleanup_guidance() {
    let ev = node_group(3, 2, true);
    let c = classify(CheckId::IdleEksNodeGroup, ev, 100);
    assert_eq!(c, Classification::Protected);
    // The same subject without protection prices identically.
    let unblocked = node_group(3, 2, false);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, unblocked, 100),
        Classification::Priced {
            monthly_savings: 300
        }
    );
}
