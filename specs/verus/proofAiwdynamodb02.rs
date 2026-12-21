#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wdynamodb02.rs"]
mod wdynamodb02;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wdynamodb02::*;

/// Concrete pricing fixture: resolved rate of 1 USD micro per unit-hour in
/// both dimensions, matching the equal-rate native consumer fixtures.
exec fn rates_resolved() -> (result: DynamoDbRates)
    ensures
        result.usd_micros_per_rcu_hour == Some(1i128) && result.usd_micros_per_wcu_hour == Some(
            1i128,
        ),
{
    DynamoDbRates { usd_micros_per_rcu_hour: Some(1i128), usd_micros_per_wcu_hour: Some(1i128) }
}

/// Concrete threshold fixture shared by the witnesses and the tests.
exec fn threshold() -> (result: i128)
    ensures
        result == 10i128,
{
    10i128
}

/// Evidence constructors are fixtures only. Classification witnesses call
/// the executable core through its Verus postcondition.
exec fn read_ev(provisioned: i128, consumed: i128, hours: i128, lookback: i128) -> (result:
    DynamoDbEvidence)
    ensures
        result.dimension == CapacityDimension::Read && result.provisioned_units == Some(provisioned)
            && result.consumed_units == Some(consumed) && result.observation_hours == Some(hours)
            && result.lookback_hours == Some(lookback) && !result.on_demand_billing
            && result.deployed_resource_digest.is_some(),
{
    DynamoDbEvidence {
        dimension: CapacityDimension::Read,
        provisioned_units: Some(provisioned),
        consumed_units: Some(consumed),
        observation_hours: Some(hours),
        lookback_hours: Some(lookback),
        on_demand_billing: false,
        deployed_resource_digest: Some([7;32]),
    }
}

exec fn write_ev(provisioned: i128, consumed: i128, hours: i128, lookback: i128) -> (result:
    DynamoDbEvidence)
    ensures
        result.dimension == CapacityDimension::Write && result.provisioned_units == Some(
            provisioned,
        ) && result.consumed_units == Some(consumed) && result.observation_hours == Some(hours)
            && result.lookback_hours == Some(lookback) && !result.on_demand_billing
            && result.deployed_resource_digest.is_some(),
{
    DynamoDbEvidence {
        dimension: CapacityDimension::Write,
        provisioned_units: Some(provisioned),
        consumed_units: Some(consumed),
        observation_hours: Some(hours),
        lookback_hours: Some(lookback),
        on_demand_billing: false,
        deployed_resource_digest: Some([7;32]),
    }
}

/// Witness 1: deployed provisioned table with excess read units, 90 RCU
/// excess over the standard monthly estimate at 1 micro/unit-hour prices
/// 65700, and the excess-write ID is not eligible for the same read evidence.
fn witness_read_priced_isolates_its_id() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let result = classify(CheckId::ExcessReadUnits, read_ev(100, 10, 744, 744), rates, t);
    assert(result == Classification::Priced { monthly_savings: 65700i128 });
    let result = classify(CheckId::ExcessWriteUnits, read_ev(100, 10, 744, 744), rates, t);
    assert(result == Classification::NotEligible);
}

/// Distinct resolved rates are selected by capacity dimension; a missing read
/// rate does not prevent independently priced write evidence.
fn witness_distinct_dimension_rates() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = DynamoDbRates {
        usd_micros_per_rcu_hour: Some(2i128),
        usd_micros_per_wcu_hour: Some(3i128),
    };
    let t = threshold();
    let read = classify(CheckId::ExcessReadUnits, read_ev(10, 0, 1, 1), rates, t);
    let write = classify(CheckId::ExcessWriteUnits, write_ev(10, 0, 1, 1), rates, t);
    assert(read == Classification::Priced { monthly_savings: 14600i128 });
    assert(write == Classification::Priced { monthly_savings: 21900i128 });
    let read_without_rate = DynamoDbRates {
        usd_micros_per_rcu_hour: None,
        usd_micros_per_wcu_hour: Some(3i128),
    };
    let read = classify(CheckId::ExcessReadUnits, read_ev(10, 0, 1, 1), read_without_rate, t);
    assert(read == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let write = classify(CheckId::ExcessWriteUnits, write_ev(10, 0, 1, 1), read_without_rate, t);
    assert(write == Classification::Priced { monthly_savings: 21900i128 });
}

/// Witness 2: the same table's write dimension, 45 WCU excess at 1 micro
/// per unit-hour => only the excess-write ID prices 32850; read evidence does
/// not satisfy that ID.
fn witness_write_priced_isolates_its_id() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let result = classify(CheckId::ExcessWriteUnits, write_ev(50, 5, 744, 744), rates, t);
    assert(result == Classification::Priced { monthly_savings: 32850i128 });
    let result = classify(CheckId::ExcessReadUnits, write_ev(50, 5, 744, 744), rates, t);
    assert(result == Classification::NotEligible);
}

/// Witness 3: an unresolved rate is explicitly NotAssessed for both IDs —
/// unknown evidence is never a zero, a negative or a savings claim.
fn witness_missing_rate_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = DynamoDbRates { usd_micros_per_rcu_hour: None, usd_micros_per_wcu_hour: None };
    let t = threshold();
    let result = classify(CheckId::ExcessReadUnits, read_ev(100, 10, 744, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let result = classify(CheckId::ExcessWriteUnits, write_ev(50, 5, 744, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Removing the observation interval (or falling below the lookback) stays
/// NotAssessed: the lookback gate never converts unknown evidence into an
/// eligible exclusion.
fn witness_short_observation_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let result = classify(CheckId::ExcessReadUnits, read_ev(100, 10, 743, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservationHours));
    let result = classify(CheckId::ExcessWriteUnits, write_ev(50, 5, 0, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservationHours));
}

/// Removing the provisioned-units field is NotAssessed, never a zero.
fn witness_missing_provisioned_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let evidence = DynamoDbEvidence { provisioned_units: None, ..read_ev(100, 10, 744, 744) };
    let result = classify(CheckId::ExcessReadUnits, evidence, rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingProvisionedUnits));
}

/// Removing the deployed identity digest is NotAssessed before any
/// eligibility or pricing decision.
fn witness_missing_deployed_identity_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let evidence = DynamoDbEvidence {
        deployed_resource_digest: None,
        ..read_ev(100, 10, 744, 744)
    };
    let result = classify(CheckId::ExcessReadUnits, evidence, rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
}

/// Missing identity never prices either dimension.
fn witness_missing_deployed_identity_write_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let evidence = DynamoDbEvidence { deployed_resource_digest: None, ..write_ev(50, 5, 744, 744) };
    let result = classify(CheckId::ExcessWriteUnits, evidence, rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
}

/// A negative rate is invalid evidence, not a priced credit.
fn witness_negative_rate_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = DynamoDbRates {
        usd_micros_per_rcu_hour: Some(-2i128),
        usd_micros_per_wcu_hour: None,
    };
    let t = threshold();
    let result = classify(CheckId::ExcessReadUnits, read_ev(100, 10, 744, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

/// Active counterexamples never match their respective checks: on-demand
/// billing has no provisioned units to trim, and cross-dimension evidence
/// is rejected for both IDs.
fn witness_active_counterexamples_not_eligible() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let on_demand = DynamoDbEvidence { on_demand_billing: true, ..read_ev(100, 10, 744, 744) };
    let result = classify(CheckId::ExcessReadUnits, on_demand, rates, t);
    assert(result == Classification::NotEligible);
    let result = classify(CheckId::ExcessWriteUnits, on_demand, rates, t);
    assert(result == Classification::NotEligible);
    let result = classify(CheckId::ExcessReadUnits, write_ev(50, 5, 744, 744), rates, t);
    assert(result == Classification::NotEligible);
    let result = classify(CheckId::ExcessWriteUnits, read_ev(100, 10, 744, 744), rates, t);
    assert(result == Classification::NotEligible);
}

/// Negative lookback is invalid evidence, not a short valid sample.
fn witness_negative_lookback_is_invalid_quantity() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let result = classify(CheckId::ExcessReadUnits, read_ev(10, 0, 1, -1), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let result = classify(CheckId::ExcessReadUnits, read_ev(10, 0, 1, 0), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    let result = classify(CheckId::ExcessWriteUnits, write_ev(10, 0, 1, -1), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let result = classify(CheckId::ExcessWriteUnits, write_ev(10, 0, 1, 0), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
}

/// The lookback boundary itself: exactly the lookback permits guidance and
/// one hour below blocks it for the write ID too.
fn witness_lookback_boundary() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let rates = rates_resolved();
    let t = threshold();
    let result = classify(CheckId::ExcessWriteUnits, write_ev(50, 5, 744, 744), rates, t);
    assert(result == Classification::Priced { monthly_savings: 32850i128 });
    let result = classify(CheckId::ExcessWriteUnits, write_ev(50, 5, 743, 744), rates, t);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservationHours));
}

/// Longer samples still use the standard billing month for a monthly
/// estimate rather than claiming multiple months of savings.
fn witness_long_sample_normalizes_month() {
    proof {
        reveal(classify_spec);
        reveal(classify_dimension_spec);
        reveal(dimension_for_check_spec);
        reveal(threshold_classification_spec);
        reveal(quantities_valid_spec);
        reveal(minimum_lookback_valid_spec);
        reveal(resolved_rate_spec);
    }
    let result = classify(
        CheckId::ExcessReadUnits,
        read_ev(100, 0, 745, 744),
        rates_resolved(),
        threshold(),
    );
    assert(result == Classification::Priced { monthly_savings: 73000i128 });
}

/// Exact threshold and adjacent values on the real threshold decision: a
/// non-positive threshold can never turn a zero into a savings claim.
fn witness_threshold_boundary() {
    proof {
        reveal(threshold_classification_spec);
    }
    let result = threshold_classification(10, 10);
    assert(result == Classification::Priced { monthly_savings: 10i128 });
    let result = threshold_classification(9, 10);
    assert(result == Classification::BelowThreshold { monthly_cost: 9i128 });
    let result = threshold_classification(11, 10);
    assert(result == Classification::Priced { monthly_savings: 11i128 });
    let result = threshold_classification(0, 0);
    assert(result == Classification::BelowThreshold { monthly_cost: 0i128 });
    let result = threshold_classification(-1i128, 0);
    assert(result == Classification::BelowThreshold { monthly_cost: -1i128 });
}

fn main() {
}

} // verus!
