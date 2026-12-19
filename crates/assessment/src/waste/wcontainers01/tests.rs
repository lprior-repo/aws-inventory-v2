use super::*;

const THRESHOLD: i128 = 100;
const NODE_RATE: i128 = 100;
const CPU_RATE: i128 = 1;

fn node_group(nodes: i128, utilization_pct: i128, blocked: bool) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: SubjectKind::EksNodeGroup,
        provisioned_nodes: Some(nodes),
        node_monthly_cost: Some(NODE_RATE),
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
        cpu_rate_per_millicore_month: Some(CPU_RATE),
        lookback_hours: Some(24),
        cleanup_blocked: blocked,
    }
}

// ---- idle EKS node group ----

#[test]
fn idle_node_group_is_priced_on_proven_quantity() {
    // 3 nodes × 100/mo = 300 >= 100 => Priced(300).
    assert_eq!(
        classify(
            CheckId::IdleEksNodeGroup,
            node_group(3, 2, false),
            THRESHOLD
        ),
        Classification::Priced {
            monthly_savings: 300
        }
    );
}

#[test]
fn utilization_at_the_idle_ceiling_still_fires() {
    // Exactly 5% is idle (inclusive ceiling).
    assert_eq!(
        classify(
            CheckId::IdleEksNodeGroup,
            node_group(3, 5, false),
            THRESHOLD
        ),
        Classification::Priced {
            monthly_savings: 300
        }
    );
}

#[test]
fn active_node_group_is_no_waste() {
    // 6% > 5% ceiling: the group carries work, no claim.
    assert_eq!(
        classify(
            CheckId::IdleEksNodeGroup,
            node_group(3, 6, false),
            THRESHOLD
        ),
        Classification::NoWaste
    );
}

#[test]
fn idle_savings_below_threshold_do_not_flag() {
    // 1 node × 100 = 100 < 101 threshold.
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(1, 2, false), 101),
        Classification::BelowThreshold {
            monthly_savings: 100
        }
    );
}

#[test]
fn zero_node_group_yields_zero_savings_below_positive_threshold() {
    assert_eq!(
        classify(
            CheckId::IdleEksNodeGroup,
            node_group(0, 2, false),
            THRESHOLD
        ),
        Classification::BelowThreshold { monthly_savings: 0 }
    );
}

#[test]
fn idle_threshold_equality_flags() {
    // savings exactly == threshold => Priced.
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(3, 2, false), 300),
        Classification::Priced {
            monthly_savings: 300
        }
    );
}

#[test]
fn idle_threshold_one_above_does_not_flag() {
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(3, 2, false), 301),
        Classification::BelowThreshold {
            monthly_savings: 300
        }
    );
}

// ---- low requested CPU ----

#[test]
fn low_requested_cpu_is_priced_on_proven_excess() {
    // requested 4000 − observed 1000 = 3000 excess × 1/milli = 3000 >= 100.
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(4000, 1000, false), THRESHOLD),
        Classification::Priced {
            monthly_savings: 3000
        }
    );
}

#[test]
fn low_cpu_threshold_equality_flags() {
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(4000, 1000, false), 3000),
        Classification::Priced {
            monthly_savings: 3000
        }
    );
}

#[test]
fn low_cpu_threshold_one_above_does_not_flag() {
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(4000, 1000, false), 3001),
        Classification::BelowThreshold {
            monthly_savings: 3000
        }
    );
}

#[test]
fn equal_request_and_observation_is_no_waste() {
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(1000, 1000, false), THRESHOLD),
        Classification::NoWaste
    );
}

#[test]
fn observed_above_request_is_no_waste_not_negative_savings() {
    // Under-provisioned is a different problem; this slice claims nothing.
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(500, 1000, false), THRESHOLD),
        Classification::NoWaste
    );
}

// ---- eligibility isolation ----

#[test]
fn pod_subject_is_not_eligible_for_the_node_group_check() {
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, pod(4000, 1000, false), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn node_group_subject_is_not_eligible_for_the_low_cpu_check() {
    assert_eq!(
        classify(CheckId::LowRequestedCpu, node_group(3, 2, false), THRESHOLD),
        Classification::NotEligible
    );
}

// ---- observation interval ----

#[test]
fn missing_lookback_is_not_assessed_for_both_ids() {
    let mut ev = node_group(3, 2, false);
    ev.lookback_hours = None;
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    let mut ev = pod(4000, 1000, false);
    ev.lookback_hours = None;
    assert_eq!(
        classify(CheckId::LowRequestedCpu, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
}

#[test]
fn out_of_range_lookback_is_invalid_quantity() {
    let mut ev = node_group(3, 2, false);
    ev.lookback_hours = Some(0);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    ev.lookback_hours = Some(745);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    ev.lookback_hours = Some(744);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::Priced {
            monthly_savings: 300
        }
    );
}

// ---- not-assessed gating (adverse cases) ----

#[test]
fn missing_node_group_evidence_is_not_assessed() {
    let mut ev = node_group(3, 2, false);
    ev.observed_utilization_pct = None;
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingUtilization)
    );
    let mut ev = node_group(3, 2, false);
    ev.provisioned_nodes = None;
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingNodeCount)
    );
    let mut ev = node_group(3, 2, false);
    ev.node_monthly_cost = None;
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingNodeCost)
    );
}

#[test]
fn missing_cpu_evidence_is_not_assessed() {
    let mut ev = pod(4000, 1000, false);
    ev.requested_cpu_millicores = None;
    assert_eq!(
        classify(CheckId::LowRequestedCpu, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu)
    );
    let mut ev = pod(4000, 1000, false);
    ev.observed_avg_cpu_millicores = None;
    assert_eq!(
        classify(CheckId::LowRequestedCpu, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingObservedCpu)
    );
    let mut ev = pod(4000, 1000, false);
    ev.cpu_rate_per_millicore_month = None;
    assert_eq!(
        classify(CheckId::LowRequestedCpu, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingCpuRate)
    );
}

#[test]
fn negative_quantities_are_invalid_for_both_ids() {
    let mut ev = node_group(-1, 2, false);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    ev = node_group(3, 101, false);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    ev = node_group(3, -1, false);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(-1, 1000, false), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(4000, -1, false), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_rates_are_invalid_rate_not_savings() {
    let mut ev = node_group(3, 2, false);
    ev.node_monthly_cost = Some(-100);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let mut ev = pod(4000, 1000, false);
    ev.cpu_rate_per_millicore_month = Some(-1);
    assert_eq!(
        classify(CheckId::LowRequestedCpu, ev, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    assert_eq!(
        classify(
            CheckId::IdleEksNodeGroup,
            node_group(i128::MAX, 2, false),
            THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    assert_eq!(
        classify(
            CheckId::LowRequestedCpu,
            ContainersEvidence {
                subject_kind: SubjectKind::WorkloadPod,
                provisioned_nodes: None,
                node_monthly_cost: None,
                observed_utilization_pct: None,
                requested_cpu_millicores: Some(i128::MAX),
                observed_avg_cpu_millicores: Some(0),
                cpu_rate_per_millicore_month: Some(100),
                lookback_hours: Some(24),
                cleanup_blocked: false,
            },
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- protection blocks cleanup guidance ----

#[test]
fn proven_protection_converts_a_flag_into_protected() {
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(3, 2, true), THRESHOLD),
        Classification::Protected
    );
    assert_eq!(
        classify(CheckId::LowRequestedCpu, pod(4000, 1000, true), THRESHOLD),
        Classification::Protected
    );
}

#[test]
fn protection_does_not_create_savings_below_threshold() {
    // 1 node × 100 = 100 < 1000: BelowThreshold stands, protection only gates
    // an actual flag.
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(1, 2, true), 1000),
        Classification::BelowThreshold {
            monthly_savings: 100
        }
    );
}

// ---- no double counting: one check yields one classification ----

#[test]
fn each_subject_matches_exactly_one_check() {
    let group = node_group(3, 2, false);
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, group, THRESHOLD),
        Classification::Priced {
            monthly_savings: 300
        }
    );
    assert_eq!(
        classify(CheckId::LowRequestedCpu, group, THRESHOLD),
        Classification::NotEligible
    );
    let workload = pod(4000, 1000, false);
    assert_eq!(
        classify(CheckId::LowRequestedCpu, workload, THRESHOLD),
        Classification::Priced {
            monthly_savings: 3000
        }
    );
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, workload, THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn duplicate_evidence_is_idempotent() {
    let ev = pod(4000, 1000, false);
    let first = classify(CheckId::LowRequestedCpu, ev, THRESHOLD);
    let second = classify(CheckId::LowRequestedCpu, ev, THRESHOLD);
    assert_eq!(first, second);
}

// ---- threshold sign ----

#[test]
fn non_positive_threshold_never_prices_zero() {
    assert_eq!(
        classify(CheckId::IdleEksNodeGroup, node_group(0, 2, false), 0),
        Classification::BelowThreshold { monthly_savings: 0 }
    );
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { monthly_savings: 0 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold {
            monthly_savings: -5
        }
    );
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::IdleEksNodeGroup.as_str(),
        "wcontainers01.idle_eks_node_group"
    );
    assert_eq!(
        CheckId::LowRequestedCpu.as_str(),
        "wcontainers01.low_requested_cpu"
    );
}
