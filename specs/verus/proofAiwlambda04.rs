#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use vstd::prelude::*;
#[path = "../../crates/assessment/src/waste/wlambda04/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/wlambda04/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
use decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason,
};

verus! {

const POLICY: LambdaPolicy = LambdaPolicy {
    retry_count_min: 100,
    recursion_depth_min: 10,
};

exec fn classifier_retry_window_quantity_is_priced_at_window_cost(e: LambdaEvidence) -> (result:
    Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count >= 100,
        e.dlq_async_complete == Some(true),
        e.retry_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == (Classification::Priced { window_savings: 10_000_000 }),
{
    let rates = LambdaRates::resolved(10_000_000);
    assert(rates.usd_scaled_per_gb_second == Some(10_000_000));
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_retry_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::savings_classification_spec);
        reveal(decision::priced_cost_spec);
        assert(decision::priced_cost_spec(10_000, 10_000_000) == Some(10_000_000));
        assert(result == (Classification::Priced { window_savings: 10_000_000 }));
    }
    result
}

exec fn classifier_recursion_window_quantity_is_priced_at_window_cost(e: LambdaEvidence) -> (result:
    Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth >= 10,
        e.recursion_guard_complete == Some(true),
        e.recursive_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == (Classification::Priced { window_savings: 10_000_000 }),
{
    let rates = LambdaRates::resolved(10_000_000);
    assert(rates.usd_scaled_per_gb_second == Some(10_000_000));
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_recursion_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::savings_classification_spec);
        reveal(decision::priced_cost_spec);
        assert(decision::priced_cost_spec(10_000, 10_000_000) == Some(10_000_000));
        assert(result == (Classification::Priced { window_savings: 10_000_000 }));
    }
    result
}

exec fn retry_window_quantity_is_unpriced_without_resolved_rate(e: LambdaEvidence) -> (result:
    Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count >= 100,
        e.dlq_async_complete == Some(true),
        e.retry_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    let rates = LambdaRates::unresolved();
    assert(rates.usd_scaled_per_gb_second == None);
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_retry_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::resolved_rate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }
    result
}

exec fn recursion_window_quantity_is_unpriced_without_resolved_rate(e: LambdaEvidence) -> (result:
    Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth >= 10,
        e.recursion_guard_complete == Some(true),
        e.recursive_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    let rates = LambdaRates::unresolved();
    assert(rates.usd_scaled_per_gb_second == None);
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_recursion_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::resolved_rate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }
    result
}

exec fn retry_window_quantity_with_negative_rate_is_invalid_rate(e: LambdaEvidence, rate: i128) -> (result:
    Classification)
    requires
        rate < 0,
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count >= 100,
        e.dlq_async_complete == Some(true),
        e.retry_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    let rates = LambdaRates::resolved(rate);
    assert(rates.usd_scaled_per_gb_second == Some(rate));
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_retry_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::resolved_rate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    }
    result
}

exec fn recursion_window_quantity_with_negative_rate_is_invalid_rate(e: LambdaEvidence, rate: i128) -> (result:
    Classification)
    requires
        rate < 0,
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth >= 10,
        e.recursion_guard_complete == Some(true),
        e.recursive_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    let rates = LambdaRates::resolved(rate);
    assert(rates.usd_scaled_per_gb_second == Some(rate));
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_recursion_spec);
        reveal(decision::signal_gate_spec);
        reveal(decision::resolved_rate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    }
    result
}

exec fn retry_missing_quantity_is_not_assessed(e: LambdaEvidence) -> (result: Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count >= 100,
        e.dlq_async_complete == Some(true),
        e.retry_gb_seconds.is_none(),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
{
    let rates = LambdaRates::unresolved();
    assert(rates.usd_scaled_per_gb_second == None);
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_retry_spec);
        reveal(decision::signal_gate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    }
    result
}

exec fn recursion_missing_quantity_is_not_assessed(e: LambdaEvidence) -> (result: Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth >= 10,
        e.recursion_guard_complete == Some(true),
        e.recursive_gb_seconds.is_none(),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
{
    let rates = LambdaRates::unresolved();
    assert(rates.usd_scaled_per_gb_second == None);
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_recursion_spec);
        reveal(decision::signal_gate_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    }
    result
}

exec fn retry_missing_dlq_async_is_not_assessed(e: LambdaEvidence) -> (result: Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count >= 100,
        e.dlq_async_complete.is_none(),
        e.retry_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let rates = LambdaRates::resolved(10_000_000);
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_retry_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    }
    result
}

exec fn recursion_missing_guard_state_is_not_assessed(e: LambdaEvidence) -> (result:
    Classification)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth >= 10,
        e.recursion_guard_complete.is_none(),
        e.recursive_gb_seconds == Some(10_000),
        e.lookback_days == Some(1),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let rates = LambdaRates::resolved(10_000_000);
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_recursion_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    }
    result
}

exec fn retry_below_count_gate_is_not_eligible(e: LambdaEvidence) -> (result: Classification)
    requires
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed == Some(true),
        e.retry_count > 0,
        e.retry_count < 100,
    ensures
        result == Classification::NotEligible,
{
    let rates = LambdaRates::unresolved();
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_spec);
        reveal(decision::classify_retry_spec);
        assert(result == Classification::NotEligible);
    }
    result
}

exec fn recursion_below_depth_gate_is_not_eligible(e: LambdaEvidence) -> (result: Classification)
    requires
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed == Some(true),
        e.recursive_chain_depth > 0,
        e.recursive_chain_depth < 10,
    ensures
        result == Classification::NotEligible,
{
    let rates = LambdaRates::unresolved();
    let result = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    proof! {
        reveal(decision::classify_spec);
        reveal(decision::classify_recursion_spec);
        assert(result == Classification::NotEligible);
    }
    result
}

exec fn deployed_identity_is_bound_to_resource(e: LambdaEvidence, digest: [u8; 32]) -> (result:
    bool)
    ensures
        result == (e.deployed_identity == Some(digest)),
{
    let result = decision::deployed_identity_matches(e, digest);
    proof! {
        assert(result == (e.deployed_identity == Some(digest)));
    }
    result
}

exec fn other_subject_digest_cannot_bind(
    e: LambdaEvidence,
    resource: [u8; 32],
    other: [u8; 32],
) -> (result: bool)
    requires
        e.deployed_identity == Some(other),
        other != resource,
    ensures
        !result,
{
    let result = decision::deployed_identity_matches(e, resource);
    proof! {
        assert(!result);
    }
    result
}

exec fn missing_identity_blocks_retry_and_recursion(e: LambdaEvidence) -> (result: (
    Classification,
    Classification,
))
    requires
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_none(),
        e.retries_observed == Some(true),
        e.recursion_observed == Some(true),
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    let rates = LambdaRates::unresolved();
    let retry = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    let recursion = decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, rates);
    let result = (retry, recursion);
    proof! {
        assert(decision::classify_retry_spec(e, POLICY, rates) == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
        assert(decision::classify_recursion_spec(e, POLICY, rates) == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
        assert(result.0 == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
        assert(result.1 == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
    }
    result
}

exec fn unknown_observation_is_not_assessed(e: LambdaEvidence) -> (result: Classification)
    requires
        e.function_class == FunctionClass::DeployedFunction,
        e.retries_observed.is_none(),
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let rates = LambdaRates::unresolved();
    let result = decision::classify(CheckId::HighRetrySpend, e, POLICY, rates);
    proof! {
        reveal(decision::classify_spec);
        reveal(decision::classify_retry_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    }
    result
}

}
