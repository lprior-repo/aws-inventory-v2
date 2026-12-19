#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers01.rs"]
mod wcontainers01;

use vstd::prelude::*;
use wcontainers01::*;

verus! {
    pub open spec fn node_group_ev(
        nodes: i128,
        utilization_pct: i128,
        blocked: bool,
        lookback_hours: Option<i128>,
    ) -> ContainersEvidence {
        ContainersEvidence {
            subject_kind: SubjectKind::EksNodeGroup,
            provisioned_nodes: Some(nodes),
            node_monthly_cost: Some(100),
            observed_utilization_pct: Some(utilization_pct),
            requested_cpu_millicores: None,
            observed_avg_cpu_millicores: None,
            cpu_rate_per_millicore_month: None,
            lookback_hours: lookback_hours,
            cleanup_blocked: blocked,
        }
    }

    pub open spec fn pod_ev(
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

    pub proof fn witness_idle_priced()
        ensures classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 300)
            == (Classification::Priced { monthly_savings: 300 })
    {
    }

    pub proof fn witness_idle_active_no_waste()
        ensures classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 6, false, Some(24)), 300)
            == Classification::NoWaste
    {
    }

    pub proof fn witness_idle_protected()
        ensures classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, true, Some(24)), 300)
            == Classification::Protected
    {
    }

    pub proof fn witness_missing_lookback()
        ensures classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, None), 300)
            == Classification::NotAssessed(NotAssessedReason::MissingLookback)
    {
    }

    pub proof fn witness_invalid_lookback()
        ensures classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(0)), 300)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    {
    }

    pub proof fn witness_pod_not_eligible_for_idle_check()
        ensures classify(CheckId::IdleEksNodeGroup, pod_ev(4000, 1000, false), 300)
            == Classification::NotEligible
    {
    }

    pub proof fn witness_node_group_not_eligible_for_low_cpu_check()
        ensures classify(CheckId::LowRequestedCpu, node_group_ev(3, 2, false, Some(24)), 300)
            == Classification::NotEligible
    {
    }

    pub proof fn witness_low_cpu_priced()
        ensures classify(CheckId::LowRequestedCpu, pod_ev(4000, 1000, false), 3000)
            == (Classification::Priced { monthly_savings: 3000 })
    {
    }

    pub proof fn witness_low_cpu_one_below_threshold()
        ensures classify(CheckId::LowRequestedCpu, pod_ev(4000, 1000, false), 3001)
            == (Classification::BelowThreshold { monthly_savings: 3000 })
    {
    }

    pub proof fn witness_low_cpu_no_waste()
        ensures classify(CheckId::LowRequestedCpu, pod_ev(1000, 1000, false), 100)
            == Classification::NoWaste
    {
    }

    pub proof fn witness_low_cpu_invalid_quantity()
        ensures classify(CheckId::LowRequestedCpu, pod_ev(-1, 1000, false), 3000)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    {
    }

    pub proof fn witness_threshold_equality_flags()
        ensures threshold_classification(300, 300)
            == (Classification::Priced { monthly_savings: 300 })
    {
    }

    pub proof fn witness_threshold_one_above_does_not_flag()
        ensures threshold_classification(299, 300)
            == (Classification::BelowThreshold { monthly_savings: 299 })
    {
    }

    pub proof fn witness_threshold_one_below_flags()
        ensures threshold_classification(301, 300)
            == (Classification::Priced { monthly_savings: 301 })
    {
    }

    pub proof fn witness_either_side_symbolic()
    {
        assert forall |s: int, t: int| either_side(s, t) by {
            match threshold_classification(s, t) {
                Classification::Priced { monthly_savings } => {
                    assert monthly_savings == s && s > 0 && s >= t;
                }
                Classification::BelowThreshold { monthly_savings } => {
                    assert monthly_savings == s && (s <= 0 || s < t);
                }
                _ => {}
            }
        };
    }
}

fn main() {
    witness_idle_priced();
    witness_idle_active_no_waste();
    witness_idle_protected();
    witness_missing_lookback();
    witness_invalid_lookback();
    witness_pod_not_eligible_for_idle_check();
    witness_node_group_not_eligible_for_low_cpu_check();
    witness_low_cpu_priced();
    witness_low_cpu_one_below_threshold();
    witness_low_cpu_no_waste();
    witness_low_cpu_invalid_quantity();
    witness_threshold_equality_flags();
    witness_threshold_one_above_does_not_flag();
    witness_threshold_one_below_flags();
    witness_either_side_symbolic();
    println!("all containers01 verus witnesses verified");
}