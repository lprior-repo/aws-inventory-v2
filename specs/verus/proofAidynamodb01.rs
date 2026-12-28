#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wdynamodb01/decision.rs"]
mod wdynamodb01;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wdynamodb01::*;

spec fn table_deployed_digest() -> [u8; 32] {
    [
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
    ]
}

spec fn index_deployed_digest() -> [u8; 32] {
    [
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
    ]
}

spec fn index_identity_digest() -> [u8; 32] {
    [
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
    ]
}

exec fn table_deployed_digest_value() -> (result: [u8; 32])
    ensures
        result == table_deployed_digest(),
{
    [
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
    ]
}

exec fn index_deployed_digest_value() -> (result: [u8; 32])
    ensures
        result == index_deployed_digest(),
{
    [
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
        8u8,
    ]
}

exec fn index_identity_digest_value() -> (result: [u8; 32])
    ensures
        result == index_identity_digest(),
{
    [
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
        9u8,
    ]
}

exec fn policy_default() -> (result: DynamoDbPolicy)
    ensures
        result.idle_read_threshold == 0 && result.min_lookback_hours == 336 && result.retention_days
            == 30 && result.savings_threshold == 100,
{
    DynamoDbPolicy {
        idle_read_threshold: 0,
        min_lookback_hours: 336,
        retention_days: 30,
        savings_threshold: 100,
    }
}

exec fn rates_read() -> (result: DynamoDbRates)
    ensures
        read_rate(result) == Some(10_000i128) && write_rate(result) == None,
{
    DynamoDbRates::resolved(10_000i128)
}

exec fn table(
    observations_available: bool,
    lookback_hours: i128,
    read_units: i128,
    read_capacity_unit_hours: i128,
    age_days: i128,
) -> (result: DynamoDbEvidence)
    ensures
        result.resource_kind == ResourceKind::Table && result.billing_mode
            == BillingMode::ProvisionedOnly && result.observations_available
            == observations_available && result.lookback_hours == Some(lookback_hours)
            && result.observed_read_units == Some(read_units) && result.table_read_units == None
            && result.age_days == age_days && result.read_capacity_unit_hours == Some(
            read_capacity_unit_hours,
        ) && result.write_capacity_unit_hours == None && result.index_identity == None
            && result.deployed_resource_digest == Some(table_deployed_digest()),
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
        deployed_resource_digest: Some(table_deployed_digest_value()),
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
    ensures
        result.resource_kind == ResourceKind::SecondaryIndex && result.billing_mode
            == BillingMode::ProvisionedOnly && result.observations_available
            == observations_available && result.lookback_hours == Some(lookback_hours)
            && result.observed_read_units == Some(index_read_units) && result.table_read_units
            == Some(table_read_units) && result.age_days == age_days
            && result.read_capacity_unit_hours == Some(read_capacity_unit_hours)
            && result.write_capacity_unit_hours == None && result.index_identity == Some(
            index_identity_digest(),
        ) && result.deployed_resource_digest == Some(index_deployed_digest()),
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
        index_identity: Some(index_identity_digest_value()),
        deployed_resource_digest: Some(index_deployed_digest_value()),
    }
}

exec fn witness_capacity_arithmetic() {
    proof {
        reveal(capacity_cost_spec);
        reveal(checked_product_spec);
    }
    let evidence = table(true, 336, 0, 100, 45);
    let policy = policy_default();
    let rates = rates_read();
    let result = classify(CheckId::IdleProvisionedTable, evidence, policy, rates);
    assert(result == Classification::Priced { monthly_savings: 100 });
}

exec fn witness_priced_gate_arithmetic() {
    proof {
        reveal(priced_gate_spec);
        reveal(capacity_cost_spec);
        reveal(checked_product_spec);
        reveal(threshold_classification_spec);
    }
    let evidence = table(true, 336, 0, 100, 45);
    let policy = policy_default();
    let rates = rates_read();
    let result = classify(CheckId::IdleProvisionedTable, evidence, policy, rates);
    assert(result == Classification::Priced { monthly_savings: 100 });
}

exec fn witness_priced_index_gate_arithmetic() {
    proof {
        reveal(priced_gate_spec);
        reveal(capacity_cost_spec);
        reveal(checked_product_spec);
        reveal(threshold_classification_spec);
        reveal(classify_idle_table_spec);
    }
    let evidence = index(true, 336, 0, 500, 200, 45);
    let policy = policy_default();
    let rates = rates_read();
    let result = classify(CheckId::UnusedSecondaryIndex, evidence, policy, rates);
    assert(result == Classification::Priced { monthly_savings: 200 });
    let wrong_check = classify(CheckId::IdleProvisionedTable, evidence, policy, rates);
    assert(wrong_check == Classification::NotEligible);
}

exec fn witness_retention_gate() {
    proof {
        reveal(priced_gate_spec);
    }
    let policy = policy_default();
    let rates = rates_read();
    let too_young = table(true, 336, 0, 100, 29);
    let below = classify(CheckId::IdleProvisionedTable, too_young, policy, rates);
    assert(below == Classification::NotEligible);
    let retained = table(true, 336, 0, 100, 30);
    assert(retained.age_days == 30 && policy.retention_days == 30);
    let retained_result = classify(CheckId::IdleProvisionedTable, retained, policy, rates);
    proof {
        reveal(classify_spec);
        reveal(classify_idle_table_spec);
        reveal(priced_gate_spec);
        reveal(capacity_cost_spec);
        reveal(checked_product_spec);
        reveal(threshold_classification_spec);
    }
    assert(retained_result == Classification::Priced { monthly_savings: 100 });
}

exec fn witness_missing_rate_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_idle_table_spec);
        reveal(classify_unused_index_spec);
    }
    let rates = DynamoDbRates::from_rates(None, None);
    let table_evidence = table(true, 336, 0, 100, 45);
    let policy = policy_default();
    let result = classify(CheckId::IdleProvisionedTable, table_evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let index_evidence = index(true, 336, 0, 500, 200, 45);
    let result = classify(CheckId::UnusedSecondaryIndex, index_evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn witness_missing_observation_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_idle_table_spec);
    }
    let policy = policy_default();
    let rates = rates_read();
    let missing_observations = table(false, 336, 0, 100, 45);
    let result = classify(CheckId::IdleProvisionedTable, missing_observations, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let insufficient_interval = table(true, 24, 0, 100, 45);
    let result = classify(CheckId::IdleProvisionedTable, insufficient_interval, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidObservation));
}

exec fn witness_missing_identity_and_quantity() {
    proof {
        reveal(classify_spec);
    }
    let mut table_evidence = table(true, 336, 0, 100, 45);
    table_evidence.deployed_resource_digest = None;
    let policy = policy_default();
    let rates = rates_read();
    let result = classify(CheckId::IdleProvisionedTable, table_evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
    let mut index_evidence = index(true, 336, 0, 500, 200, 45);
    index_evidence.read_capacity_unit_hours = None;
    let result = classify(CheckId::UnusedSecondaryIndex, index_evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
}

exec fn witness_active_counterexamples_not_eligible() {
    proof {
        reveal(classify_spec);
        reveal(classify_idle_table_spec);
        reveal(classify_unused_index_spec);
    }
    let policy = policy_default();
    let rates = rates_read();
    let active_table = table(true, 336, 5, 100, 45);
    let result = classify(CheckId::IdleProvisionedTable, active_table, policy, rates);
    assert(result == Classification::NotEligible);
    let active_index = index(true, 336, 7, 500, 200, 45);
    let result = classify(CheckId::UnusedSecondaryIndex, active_index, policy, rates);
    assert(result == Classification::NotEligible);
    let idle_parent = index(true, 336, 0, 0, 200, 45);
    let result = classify(CheckId::UnusedSecondaryIndex, idle_parent, policy, rates);
    assert(result == Classification::NotEligible);
}

exec fn witness_threshold_boundary() {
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

exec fn witness_invalid_pricing_evidence() {
    proof {
        reveal(classify_spec);
        reveal(quantities_valid);
    }
    let mut evidence = table(true, 336, 0, 100, 45);
    evidence.read_capacity_unit_hours = Some(-1i128);
    let policy = policy_default();
    let rates = rates_read();
    let result = classify(CheckId::IdleProvisionedTable, evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let invalid_rates = DynamoDbRates::from_rates(Some(-2i128), None);
    let evidence = table(true, 336, 0, 100, 45);
    let result = classify(CheckId::IdleProvisionedTable, evidence, policy, invalid_rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

exec fn witness_either_side_holds() {
    let at = threshold_classification(100, 100);
    let below = threshold_classification(99, 100);
    let above = threshold_classification(101, 100);
    let zero = threshold_classification(0, 100);
    assert(at == Classification::Priced { monthly_savings: 100 });
    assert(below == Classification::BelowThreshold { monthly_cost: 99 });
    assert(above == Classification::Priced { monthly_savings: 101 });
    assert(zero == Classification::BelowThreshold { monthly_cost: 0 });
    proof {
        reveal(threshold_classification_spec);
        reveal(either_side);
        assert(either_side(100, 100));
        assert(either_side(99, 100));
        assert(either_side(101, 100));
        assert(either_side(0, 100));
    }
}

fn main() {
}

}
