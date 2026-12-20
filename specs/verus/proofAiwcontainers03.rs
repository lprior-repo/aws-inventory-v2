#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wcontainers03.rs"]
mod wcontainers03;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {
    use wcontainers03::*;

    /// Concrete policy fixture: monthly cost gates of 10 for volumes and 24 for
    /// clusters, with a 30-day idle lookback. Rust consumer tests separately pin these
    /// values to `ContainersPolicy::default_policy()`.
    exec fn policy_default() -> (result: ContainersPolicy)
        ensures result.volume_threshold == 10
            && result.cluster_threshold == 24
            && result.retention_days == 30,
    {
        ContainersPolicy {
            volume_threshold: 10,
            cluster_threshold: 24,
            retention_days: 30,
        }
    }

    /// All rates resolved at 1 per unit — the concrete pricing fixture used by
    /// the witnesses and the unit tests.
    exec fn rates_all() -> (result: ContainersRates)
        ensures result.rate_per_unit == Some(1i128),
    {
        ContainersRates {
            rate_per_unit: Some(1i128),
        }
    }

    /// Evidence constructors are fixtures only. Classification witnesses call
    /// the executable core through its Verus postcondition.
    exec fn volume(unattached: bool, gib: i128, age_days: i128) -> (result: ContainersEvidence)
        ensures result.resource_kind == ResourceKind::PersistentVolume
            && result.unattached == unattached
            && result.nodes_observed
            && result.node_count == 0
            && result.quantity == gib
            && result.age_days == age_days,
    {
        ContainersEvidence {
            resource_kind: ResourceKind::PersistentVolume,
            unattached,
            nodes_observed: true,
            node_count: 0,
            quantity: gib,
            age_days,
        }
    }

    exec fn cluster(
        nodes_observed: bool,
        node_count: i128,
        cluster_hours: i128,
        age_days: i128,
    ) -> (result: ContainersEvidence)
        ensures result.resource_kind == ResourceKind::EksCluster
            && !result.unattached
            && result.nodes_observed == nodes_observed
            && result.node_count == node_count
            && result.quantity == cluster_hours
            && result.age_days == age_days,
    {
        ContainersEvidence {
            resource_kind: ResourceKind::EksCluster,
            unattached: false,
            nodes_observed,
            node_count,
            quantity: cluster_hours,
            age_days,
        }
    }

    /// Witness 1: deployed unattached volume, 10 GiB at 1/GiB-month = 10 >=
    /// threshold, idle 45 >= 30 days => only the volume ID prices 10.
    fn witness_volume_priced() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, 10, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::Priced { monthly_savings: 10 });
        let result = classify(
            CheckId::EmptyCluster,
            volume(true, 10, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Witness 2: deployed empty cluster, zero observed nodes and 24 cluster-hours
    /// at 1/hour = 24 >= threshold, idle 45 days => only the cluster ID prices 24.
    fn witness_cluster_priced() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::EmptyCluster,
            cluster(true, 0, 24, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::Priced { monthly_savings: 24 });
        let result = classify(
            CheckId::UnattachedVolume,
            cluster(true, 0, 24, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Witness 3: removing the dependency rate makes both IDs explicitly
    /// NotAssessed, even inside the retention lookback; neither claims savings.
    fn witness_missing_rate_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let rates = ContainersRates { rate_per_unit: None };
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, 10, 0),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
        let result = classify(
            CheckId::EmptyCluster,
            cluster(true, 0, 24, 0),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Removing the observation interval remains MissingObservation rather than
    /// being hidden as NotEligible by the retention gate.
    fn witness_missing_observation_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::EmptyCluster,
            cluster(false, 0, 24, 0),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    }

    /// A negative observed node count is invalid evidence, not an active empty
    /// cluster and not a retention exclusion.
    fn witness_invalid_observation_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::EmptyCluster,
            cluster(true, -1i128, 24, 0),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidObservation));
    }

    /// Active counterexamples never match their respective checks.
    fn witness_active_counterexamples_not_eligible() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::UnattachedVolume,
            volume(false, 10, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotEligible);
        let result = classify(
            CheckId::EmptyCluster,
            cluster(true, 3, 24, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Retention blocks cleanup guidance below the lookback and permits it at
    /// the exact adjacent day once all required evidence is present.
    fn witness_retention_lookback_boundary() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, 10, 29),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotEligible);
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, 10, 30),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::Priced { monthly_savings: 10 });
    }

    /// Exact threshold and adjacent values on the real threshold decision.
    fn witness_threshold_boundary() {
        proof {
            reveal(threshold_classification_spec);
        }
        let result = threshold_classification(10, 10);
        assert(result == Classification::Priced { monthly_savings: 10 });
        let result = threshold_classification(9, 10);
        assert(result == Classification::BelowThreshold { monthly_cost: 9 });
        let result = threshold_classification(11, 10);
        assert(result == Classification::Priced { monthly_savings: 11 });
        let result = threshold_classification(-1i128, 10);
        assert(result == Classification::BelowThreshold { monthly_cost: -1i128 });
    }

    /// Invalid quantities and rates are not-assessed, never priced deltas.
    fn witness_invalid_pricing_evidence() {
        proof {
            reveal(classify_spec);
            reveal(classify_volume_spec);
            reveal(classify_cluster_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, -1i128, 45),
            policy_default(),
            rates_all(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        let rates = ContainersRates { rate_per_unit: Some(-2i128) };
        let result = classify(
            CheckId::UnattachedVolume,
            volume(true, 10, 45),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    }

    fn main() {}
}
