#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wdynamodb03.rs"]
mod wdynamodb03;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wdynamodb03::*;

fn policy() -> (result: DynamoDbPolicy)
    ensures
        result.minimum_premium_threshold == 10,
        result.billing_delta_threshold == 10,
        result.retention_days == 30,
{
    DynamoDbPolicy {
        minimum_premium_threshold: 10,
        billing_delta_threshold: 10,
        retention_days: 30,
    }
}

fn unresolved_rate() -> (result: DynamoDbRates)
    ensures
        result.rate_per_capacity_hour() == None,
{
    DynamoDbRates { rate_per_capacity_hour: None }
}

fn evidence() -> (result: DynamoDbEvidence)
    ensures
        result.deployed_table,
        result.billing_mode == BillingMode::Provisioned,
        result.scaling_policy_observed,
        result.interval_observed,
        result.scope_observed,
        result.min_capacity_observed,
        result.demand_observed,
        result.interval_hours == 720,
        result.dependency_scope == 1,
        result.read_min_capacity == 3,
        result.write_min_capacity == 3,
        result.read_demand_floor == 1,
        result.write_demand_floor == 1,
        result.age_days == 45,
{
    DynamoDbEvidence {
        deployed_table: true,
        billing_mode: BillingMode::Provisioned,
        scaling_policy_observed: true,
        interval_observed: true,
        scope_observed: true,
        min_capacity_observed: true,
        demand_observed: true,
        billing_quantity_observed: false,
        provisioned_request_units: 0,
        on_demand_request_units: 0,
        costs_observed: false,
        provisioned_rate_micros_per_request: 0,
        on_demand_rate_micros_per_request: 0,
        interval_hours: 720,
        dependency_scope: 1,
        read_min_capacity: 3,
        write_min_capacity: 3,
        read_demand_floor: 1,
        write_demand_floor: 1,
        age_days: 45,
        protected: false,
        retained: false,
    }
}

/// Production currently has no capacity-hour price resolver. With validated
/// deployed scaling evidence but no authoritative rate, premium stays unknown.
fn witness_deployed_premium_requires_rate() {
    let ev = evidence();
    let policy = policy();
    let rates = unresolved_rate();
    let premium = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    let billing = classify(CheckId::ProvisionedVsOnDemand, ev, policy, rates);
    assert(premium == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(billing == Classification::NotAssessed(NotAssessedReason::MissingCosts));
}

/// The second stable ID consumes the validated monthly cost delta and not
/// the scaling premium evidence.
fn witness_billing_id_isolated() {
    let mut ev = evidence();
    ev.costs_observed = true;
    ev.billing_quantity_observed = true;
    ev.provisioned_request_units = 1;
    ev.on_demand_request_units = 1;
    ev.provisioned_rate_micros_per_request = 100;
    ev.on_demand_rate_micros_per_request = 80;
    let policy = policy();
    let rates = unresolved_rate();
    let billing = classify(CheckId::ProvisionedVsOnDemand, ev, policy, rates);
    let premium = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    assert(billing == Classification::Priced { monthly_savings: 20 });
    assert(premium == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// A positive interval delta that rounds down below one monthly micro is
/// ineligible in both the executable classifier and its specification.
fn witness_billing_monthly_rounds_to_zero() {
    let mut ev = evidence();
    ev.interval_hours = 721;
    ev.billing_quantity_observed = true;
    ev.provisioned_request_units = 1;
    ev.on_demand_request_units = 1;
    ev.costs_observed = true;
    ev.provisioned_rate_micros_per_request = 1;
    ev.on_demand_rate_micros_per_request = 0;
    assert(classify(CheckId::ProvisionedVsOnDemand, ev, policy(), unresolved_rate())
        == Classification::NotEligible);
}

fn witness_negative_billing_quantity_rejected() {
    let mut premium_ev = evidence();
    premium_ev.provisioned_request_units = -1;
    assert(classify(CheckId::AutoscalingMinimumPremium, premium_ev, policy(), unresolved_rate())
        == Classification::NotAssessed(NotAssessedReason::InvalidEvidence));
    premium_ev = evidence();
    premium_ev.on_demand_request_units = -1;
    assert(classify(CheckId::AutoscalingMinimumPremium, premium_ev, policy(), unresolved_rate())
        == Classification::NotAssessed(NotAssessedReason::InvalidEvidence));

    let mut ev = evidence();
    ev.billing_quantity_observed = true;
    ev.provisioned_request_units = -1;
    ev.on_demand_request_units = -1;
    ev.costs_observed = true;
    ev.provisioned_rate_micros_per_request = 100;
    ev.on_demand_rate_micros_per_request = 80;
    assert(classify(CheckId::ProvisionedVsOnDemand, ev, policy(), unresolved_rate())
        == Classification::NotAssessed(NotAssessedReason::InvalidEvidence));
}

/// Missing interval, scope or demand stays unknown and cannot produce a
/// priced component; the immediately following valid assessment still lacks
/// a rate and remains unpriced.
fn witness_missing_observation_without_authoritative_rate() {
    let mut ev = evidence();
    let policy = policy();
    let rates = unresolved_rate();
    ev.interval_observed = false;
    let no_interval = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    assert(no_interval == Classification::NotAssessed(
        NotAssessedReason::MissingObservationInterval,
    ));
    ev.interval_observed = true;
    ev.scope_observed = false;
    let no_scope = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    assert(no_scope == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    ev.scope_observed = true;
    ev.demand_observed = false;
    let no_demand = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    assert(no_demand == Classification::NotAssessed(NotAssessedReason::MissingDemand));
    ev.demand_observed = true;
    let recovered = classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates);
    assert(recovered == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Active counterexamples are rejected, while the exact threshold and its
/// adjacent lower value are distinguished by the real threshold helper.
fn witness_adverse_and_threshold_boundaries() {
    let mut ev = evidence();
    let policy = policy();
    let rates = unresolved_rate();
    ev.read_demand_floor = ev.read_min_capacity;
    ev.write_demand_floor = ev.write_min_capacity;
    assert(classify(CheckId::AutoscalingMinimumPremium, ev, policy, rates)
        == Classification::NotEligible);
    ev = evidence();
    ev.billing_mode = BillingMode::OnDemand;
    assert(classify(CheckId::ProvisionedVsOnDemand, ev, policy, rates)
        == Classification::NotEligible);
    assert(threshold_classification(10, 10) == Classification::Priced { monthly_savings: 10 });
    assert(threshold_classification(9, 10) == Classification::BelowThreshold { monthly_delta: 9 });
}

fn main() {
}

} // verus!
