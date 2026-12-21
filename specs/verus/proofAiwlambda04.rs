#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wlambda04/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason,
};
use vstd::prelude::*;

verus! {

const POLICY: LambdaPolicy = LambdaPolicy {
    retry_threshold: 10_000_000,
    recursion_threshold: 10_000_000,
    min_lookback_days: 7,
    retention_days: 30,
};

const RATES: LambdaRates = LambdaRates { usd_micros_per_gb_second: Some(1_000) };

/// Both positive IDs price only their own evidenced monthly GB-second quantity
/// using the production classifier's specification.
proof fn retry_active_quantity_prices(e: LambdaEvidence)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed,
        e.retry_count > 0,
        e.retry_gb_seconds == Some(10_000),
        e.lookback_days == Some(30),
    ensures
        decision::classify(CheckId::HighRetrySpend, e, POLICY, RATES) == (Classification::Priced {
            monthly_savings: 10_000_000,
        }),
{
    reveal(decision::classify_spec);
    reveal(decision::classify_retry_spec);
    reveal(decision::signal_gate_spec);
    reveal(decision::resolved_rate_spec);
    reveal(decision::priced_cost_spec);
    reveal(decision::threshold_classification_spec);
    assert(e.lookback_days.unwrap() >= POLICY.retention_days);
}

proof fn recursion_active_quantity_prices(e: LambdaEvidence)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed,
        e.recursive_cycles > 0,
        e.recursive_gb_seconds == Some(10_000),
        e.lookback_days == Some(30),
    ensures
        decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, RATES) == (
        Classification::Priced { monthly_savings: 10_000_000 }),
{
    reveal(decision::classify_spec);
    reveal(decision::classify_recursion_spec);
    reveal(decision::signal_gate_spec);
    reveal(decision::resolved_rate_spec);
    reveal(decision::priced_cost_spec);
    reveal(decision::threshold_classification_spec);
    assert(e.lookback_days.unwrap() >= POLICY.retention_days);
}

/// Active telemetry is not enough to invent missing retry spend scope.
proof fn retry_missing_quantity_is_not_assessed(e: LambdaEvidence)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.retries_observed,
        e.retry_count > 0,
        e.retry_gb_seconds.is_none(),
        e.lookback_days == Some(30),
    ensures
        decision::classify(CheckId::HighRetrySpend, e, POLICY, RATES) == (
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)),
{
    reveal(decision::classify_spec);
    reveal(decision::classify_retry_spec);
    reveal(decision::signal_gate_spec);
}

/// Active recursion telemetry is not enough to invent missing cost scope.
proof fn recursion_missing_quantity_is_not_assessed(e: LambdaEvidence)
    requires
        decision::quantities_valid_spec(e),
        e.function_class == FunctionClass::DeployedFunction,
        e.deployed_identity.is_some(),
        e.recursion_observed,
        e.recursive_cycles > 0,
        e.recursive_gb_seconds.is_none(),
        e.lookback_days == Some(30),
    ensures
        decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, RATES) == (
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)),
{
    reveal(decision::classify_spec);
    reveal(decision::classify_recursion_spec);
    reveal(decision::signal_gate_spec);
}

/// The same missing resource scope blocks either ID independently.
/// The proof consumes the same helper used by the public assessment binding.
proof fn deployed_identity_is_bound_to_resource(e: LambdaEvidence, digest: [u8; 32])
    ensures
        decision::deployed_identity_matches(e, digest) == (e.deployed_identity == Some(digest)),
{
    reveal(decision::deployed_identity_matches_spec);
}

proof fn other_subject_digest_cannot_bind(e: LambdaEvidence, resource: [u8; 32], other: [u8; 32])
    requires
        e.deployed_identity == Some(other),
        other != resource,
    ensures
        !decision::deployed_identity_matches(e, resource),
{
    reveal(decision::deployed_identity_matches_spec);
}

proof fn missing_identity_blocks_retry_and_recursion(e: LambdaEvidence)
    requires
        e.deployed_identity.is_none(),
    ensures
        decision::classify(CheckId::HighRetrySpend, e, POLICY, RATES) == (
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)),
        decision::classify(CheckId::RecursiveInvocationCost, e, POLICY, RATES) == (
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)),
{
    reveal(decision::classify_spec);
    reveal(decision::classify_retry_spec);
    reveal(decision::classify_recursion_spec);
}

} // verus!
