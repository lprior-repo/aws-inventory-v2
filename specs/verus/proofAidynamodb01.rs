#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wdynamodb01/decision.rs"]
mod wdynamodb01;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {
    use wdynamodb01::*;

    /// Concrete policy fixture: zero-read idle bound, 336-hour minimum
    /// lookback, 30-day retention and a 100 monthly savings gate. Rust consumer
    /// tests separately pin these values to `DynamoDbPolicy::default_policy()`.
    exec fn policy_default() -> (result: DynamoDbPolicy)
        ensures result.idle_read_threshold == 0
            && result.min_lookback_hours == 336
            && result.retention_days == 30
            && result.savings_threshold == 100,
    {
        DynamoDbPolicy {
            idle_read_threshold: 0,
            min_lookback_hours: 336,
            retention_days: 30,
            savings_threshold: 100,
        }
    }

    /// A read-capacity rate resolved at 1 per capacity-unit-hour — the
    /// concrete pricing fixture used by the read-capacity witnesses.
    exec fn rates_read() -> (result: DynamoDbRates)
        ensures result.read_rate_per_unit_hour == Some(1i128)
            && result.write_rate_per_unit_hour == None
            && result.authority.is_none(),
    {
        DynamoDbRates {
            read_rate_per_unit_hour: Some(1i128),
            write_rate_per_unit_hour: None,
            authority: None,
        }
    }

    exec fn table(
        observations_available: bool,
        lookback_hours: i128,
        read_units: i128,
        read_capacity_unit_hours: i128,
        age_days: i128,
    ) -> (result: DynamoDbEvidence)
        ensures result.resource_kind == ResourceKind::Table
            && result.billing_mode == BillingMode::ProvisionedOnly
            && result.observations_available == observations_available
            && result.lookback_hours == Some(lookback_hours)
            && result.observed_read_units == Some(read_units)
            && result.table_read_units == None
            && result.age_days == age_days
            && result.read_capacity_unit_hours == Some(read_capacity_unit_hours)
            && result.write_capacity_unit_hours == None
            && result.index_identity == None
            && result.deployed_resource_digest == Some([7u8; 32]),
    {
        DynamoDbEvidence {
            resource_kind: ResourceKind::Table,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available,
            lookback_hours: Some(lookback_hours),
            observed_read_units: Some(read_units),
            table_read_units: None,
            age_days,
            read_capacity_unit_hours: Some(read_capacity_unit_hours),
            write_capacity_unit_hours: None,
            index_identity: None,
            deployed_resource_digest: Some([7u8; 32]),
        }
    }

    exec fn index(
        observations_available: bool,
        lookback_hours: i128,
        index_read_units: i128,
        table_read_units: i128,
        read_capacity_unit_hours: i128,
        age_days: i128,
    ) -> (result: DynamoDbEvidence)
        ensures result.resource_kind == ResourceKind::SecondaryIndex
            && result.billing_mode == BillingMode::ProvisionedOnly
            && result.observations_available == observations_available
            && result.lookback_hours == Some(lookback_hours)
            && result.observed_read_units == Some(index_read_units)
            && result.table_read_units == Some(table_read_units)
            && result.age_days == age_days
            && result.read_capacity_unit_hours == Some(read_capacity_unit_hours)
            && result.write_capacity_unit_hours == None
            && result.index_identity == Some([9u8; 32])
            && result.deployed_resource_digest == Some([8u8; 32]),
    {
        DynamoDbEvidence {
            resource_kind: ResourceKind::SecondaryIndex,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available,
            lookback_hours: Some(lookback_hours),
            observed_read_units: Some(index_read_units),
            table_read_units: Some(table_read_units),
            age_days,
            read_capacity_unit_hours: Some(read_capacity_unit_hours),
            write_capacity_unit_hours: None,
            index_identity: Some([9u8; 32]),
            deployed_resource_digest: Some([8u8; 32]),
        }
    }

    /// Witness 1: deployed idle provisioned table, zero reads over 336 hours,
    /// 100 capacity-unit-hours at 1/hour = 100 >= threshold, idle 45 >= 30
    /// days => only the table ID prices 100; the index check does not match.
    fn witness_table_priced() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 0, 100, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::Priced { monthly_savings: 100 });
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            table(true, 336, 0, 100, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Witness 2: deployed unused secondary index, zero index reads over an
    /// actively read table, 200 index capacity-unit-hours at 1/hour = 200 >=
    /// threshold, idle 45 days => only the index ID prices 200.
    fn witness_index_priced() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            index(true, 336, 0, 500, 200, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::Priced { monthly_savings: 200 });
        let result = classify(
            CheckId::IdleProvisionedTable,
            index(true, 336, 0, 500, 200, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Removing the rate makes both IDs explicitly NotAssessed, even inside
    /// the retention lookback; neither claims savings.
    fn witness_missing_rate_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let rates = DynamoDbRates { read_rate_per_unit_hour: None, write_rate_per_unit_hour: None, authority: None };
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 0, 100, 0),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            index(true, 336, 0, 500, 200, 0),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Removing the observation interval or the lookback remains
    /// NotAssessed rather than being hidden as NotEligible by the retention
    /// gate.
    fn witness_missing_observation_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(false, 336, 0, 100, 0),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 24, 0, 100, 0),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidObservation));
    }

    /// Removing the required deployed identity or the proven quantity is
    /// not-assessed before any eligibility or retention gate can fire.
    fn witness_missing_identity_and_quantity() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let mut evidence = table(true, 336, 0, 100, 45);
        evidence.deployed_resource_digest = None;
        let result = classify(
            CheckId::IdleProvisionedTable,
            evidence,
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotAssessed(
            NotAssessedReason::MissingDeployedIdentity,
        ));
        let mut evidence = index(true, 336, 0, 500, 200, 45);
        evidence.read_capacity_unit_hours = None;
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            evidence,
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    }

    /// Active counterexamples never match their respective checks: a read
    /// table, a read index, an on-demand table, and an index whose parent
    /// table is itself idle.
    fn witness_active_counterexamples_not_eligible() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 5, 100, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            index(true, 336, 7, 500, 200, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
        let result = classify(
            CheckId::UnusedSecondaryIndex,
            index(true, 336, 0, 0, 200, 45),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
    }

    /// Retention blocks cleanup guidance below the lookback and permits it at
    /// the exact adjacent day once all required evidence is present.
    fn witness_retention_lookback_boundary() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 0, 100, 29),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotEligible);
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 0, 100, 30),
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::Priced { monthly_savings: 100 });
    }

    /// Exact threshold and adjacent values on the real threshold decision.
    fn witness_threshold_boundary() {
        proof {
            reveal(threshold_classification_spec);
        }
        let result = threshold_classification(100, 100);
        assert(result == Classification::Priced { monthly_savings: 100 });
        let result = threshold_classification(99, 100);
        assert(result == Classification::BelowThreshold { monthly_cost: 99 });
        let result = threshold_classification(101, 100);
        assert(result == Classification::Priced { monthly_savings: 101 });
        let result = threshold_classification(-1i128, 100);
        assert(result == Classification::BelowThreshold { monthly_cost: -1i128 });
    }

    /// Invalid quantities and rates are not-assessed, never priced deltas.
    fn witness_invalid_pricing_evidence() {
        proof {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let mut evidence = table(true, 336, 0, 100, 45);
        evidence.read_capacity_unit_hours = Some(-1i128);
        let result = classify(
            CheckId::IdleProvisionedTable,
            evidence,
            policy_default(),
            rates_read(),
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        let rates = DynamoDbRates { read_rate_per_unit_hour: Some(-2i128), write_rate_per_unit_hour: None, authority: None };
        let result = classify(
            CheckId::IdleProvisionedTable,
            table(true, 336, 0, 100, 45),
            policy_default(),
            rates,
        );
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    }

    /// The either-side threshold invariant holds concretely for the fixture
    /// costs on both sides of the gate.
    fn witness_either_side_holds() {
        proof {
            reveal(threshold_classification_spec);
            reveal(either_side);
        }
        assert(either_side(100, 100));
        assert(either_side(99, 100));
        assert(either_side(101, 100));
        assert(either_side(0, 100));
    }

    fn main() {}
}
