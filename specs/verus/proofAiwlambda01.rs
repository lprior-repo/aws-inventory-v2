#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use decision::*;

exec fn policy() -> (result: LambdaPolicy)
    ensures
        result.idle_threshold == 1_000_000 && result.excess_threshold == 1_000_000
            && result.retention_days == 7,
{
    LambdaPolicy { idle_threshold: 1_000_000, excess_threshold: 1_000_000, retention_days: 7 }
}

exec fn price_source_digest() -> (result: [u8; 32])
    ensures
        result == [5u8;32],
{
    [5u8;32]
}

spec fn quote_unit_code_spec() -> u8 {
    1
}

spec fn quote_currency_code_spec() -> u8 {
    1
}

spec fn quote_date_spec() -> u64 {
    20260301
}

exec fn memory_digest() -> (result: [u8; 32])
    ensures
        result == region_digest_spec(),
{
    region_digest()
}

spec fn memory_digest_spec() -> [u8; 32] {
    [
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
        1u8,
    ]
}

spec fn region_digest_spec() -> [u8; 32] {
    [4u8;32]
}

exec fn region_digest() -> (result: [u8; 32])
    ensures
        result == region_digest_spec(),
{
    [4u8;32]
}

spec fn deployed_digest_spec() -> [u8; 32] {
    [
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
        2u8,
    ]
}

exec fn deployed_digest() -> (result: [u8; 32])
    ensures
        result == deployed_digest_spec(),
{
    [2u8;32]
}

exec fn other_region_digest() -> (result: [u8; 32])
    ensures
        result != region_digest_spec(),
{
    [3u8;32]
}

exec fn evidence(
    kind: ResourceKind,
    provisioned: Option<i128>,
    hours: Option<i128>,
    invocations: Option<i128>,
    peak: Option<i128>,
    age: i128,
) -> (result: LambdaEvidence)
    ensures
        result.resource_kind == kind && result.provisioned_concurrency == provisioned
            && result.lookback_hours == hours && result.observed_invocations == invocations
            && result.observed_peak_concurrency == peak && result.memory_mib == Some(128)
            && result.region_digest == Some(region_digest_spec()) && result.deployed_resource_digest
            == Some(deployed_digest_spec()) && result.age_days == age,
{
    let region: [u8; 32] = region_digest();
    let deployed: [u8; 32] = deployed_digest();
    LambdaEvidence {
        resource_kind: kind,
        provisioned_concurrency: provisioned,
        lookback_hours: hours,
        observed_invocations: invocations,
        observed_peak_concurrency: peak,
        memory_mib: Some(128),
        region_digest: Some(region),
        deployed_resource_digest: Some(deployed),
        age_days: age,
    }
}

exec fn rate() -> (result: ResolvedRate)
    ensures
        resolved_rate_spec(result) == Some(1_125_000) && result.usd_micros_per_concurrency_hour
            == Some(1_125_000) && result.memory_mib == Some(128) && result.region_digest == Some(
            region_digest_spec(),
        ) && result.source_digest == Some(price_source_digest()),
{
    let hourly_rate = decision::rate_micros_per_concurrency_hour(25_000_000, 128);
    let result = ResolvedRate::for_published_quote(
        hourly_rate,
        Some(128),
        Some(region_digest()),
        Some(price_source_digest()),
    );
    proof! {
        assert(resolved_rate_spec(result) == Some(1_125_000)) by {
            reveal(decision::resolved_rate_spec);
        }
    }
    result
}

/// Linked to the production `decision.rs` executable `classify` function.
exec fn idle_priced_only() {
    let idle = evidence(ResourceKind::LambdaFunction, Some(10), Some(744), Some(0), None, 14);
    let result = classify(CheckId::IdleProvisionedConcurrency, idle, policy(), rate());
    assert(result == Classification::Priced { monthly_savings: 8_212_500_000 }) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_level_product_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::threshold_classification_spec);
    }
    let caller_minted = ResolvedRate::for_memory(
        Some(1i128),
        Some(128),
        Some(region_digest()),
        Some(price_source_digest()),
    );
    let forged_authority = ResolvedRate::for_published_quote(
        Some(1i128),
        Some(128),
        Some(region_digest()),
        None,
    );
    let forged_result = classify(
        CheckId::IdleProvisionedConcurrency,
        idle,
        policy(),
        forged_authority,
    );
    assert(forged_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    let forged_result = classify(
        CheckId::IdleProvisionedConcurrency,
        idle,
        policy(),
        caller_minted,
    );
    assert(forged_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    let mut idle_with_peak = idle;
    idle_with_peak.observed_peak_concurrency = Some(0);
    let other = classify(CheckId::ExcessProvisionedConcurrency, idle_with_peak, policy(), rate());
    assert(other == Classification::NotEligible) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
    }
}

/// Deployed function with observed peak below provisioned level prices only excess.
exec fn excess_priced_only() {
    let excess = evidence(
        ResourceKind::LambdaFunction,
        Some(10),
        Some(744),
        Some(120),
        Some(3),
        14,
    );
    let result = classify(CheckId::ExcessProvisionedConcurrency, excess, policy(), rate());
    assert(result == Classification::Priced { monthly_savings: 5_748_750_000 }) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::checked_excess_product_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::threshold_classification_spec);
    }
    let mut missing_interval = excess;
    missing_interval.lookback_hours = None;
    let missing_result = classify(
        CheckId::ExcessProvisionedConcurrency,
        missing_interval,
        policy(),
        rate(),
    );
    assert(missing_result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    let recovery = classify(CheckId::ExcessProvisionedConcurrency, excess, policy(), rate());
    assert(recovery == Classification::Priced { monthly_savings: 5_748_750_000 }) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::checked_excess_product_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::threshold_classification_spec);
    }
    assert(missing_result != recovery);
    let other = classify(CheckId::IdleProvisionedConcurrency, excess, policy(), rate());
    assert(other == Classification::NotEligible) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
    }
}

/// Missing interval and active counterexample both reject savings on the real core.
exec fn missing_and_active_are_not_success() {
    let missing = evidence(ResourceKind::LambdaFunction, Some(4), None, Some(3), Some(2), 7);
    let missing_result = classify(CheckId::ExcessProvisionedConcurrency, missing, policy(), rate());
    assert(missing_result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    let zero = evidence(ResourceKind::LambdaFunction, Some(4), Some(5), Some(0), Some(2), 7);
    let zero_result = classify(CheckId::ExcessProvisionedConcurrency, zero, policy(), rate());
    assert(zero_result == Classification::NotEligible);
    let zero_missing_peak = evidence(
        ResourceKind::LambdaFunction,
        Some(4),
        Some(5),
        Some(0),
        None,
        7,
    );
    let zero_missing_peak_result = classify(
        CheckId::ExcessProvisionedConcurrency,
        zero_missing_peak,
        policy(),
        rate(),
    );
    assert(zero_missing_peak_result == Classification::NotAssessed(
        NotAssessedReason::MissingPeakObservation,
    ));
    let active = evidence(ResourceKind::LambdaFunction, Some(4), Some(5), Some(12), Some(4), 7);
    let active_result = classify(CheckId::ExcessProvisionedConcurrency, active, policy(), rate());
    assert(active_result == Classification::NotEligible);
    let wrong_kind = evidence(ResourceKind::Other, Some(4), Some(5), Some(0), Some(2), 7);
    let wrong_kind_result = classify(
        CheckId::IdleProvisionedConcurrency,
        wrong_kind,
        policy(),
        rate(),
    );
    assert(wrong_kind_result == Classification::NotEligible);
    let mut missing_scope = evidence(
        ResourceKind::LambdaFunction,
        Some(2),
        Some(5),
        Some(0),
        None,
        7,
    );
    missing_scope.deployed_resource_digest = None;
    let missing_scope_result = classify(
        CheckId::IdleProvisionedConcurrency,
        missing_scope,
        policy(),
        rate(),
    );
    assert(missing_scope_result == Classification::NotAssessed(
        NotAssessedReason::MissingDeployedIdentity,
    ));
    let missing_rate = ResolvedRate::unbound(None);
    let complete = evidence(ResourceKind::LambdaFunction, Some(2), Some(5), Some(0), None, 7);
    let missing_rate_result = classify(
        CheckId::IdleProvisionedConcurrency,
        complete,
        policy(),
        missing_rate,
    );
    assert(missing_rate_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    let mismatched_digest = other_region_digest();
    let mismatched_rate = ResolvedRate::for_published_quote(
        Some(1i128),
        Some(128),
        Some(mismatched_digest),
        Some(price_source_digest()),
    );
    let mismatched_result = classify(
        CheckId::IdleProvisionedConcurrency,
        complete,
        policy(),
        mismatched_rate,
    );
    assert(mismatched_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

exec fn threshold_and_retention_boundaries() {
    let at_threshold = threshold_classification(1_460, 1_460);
    assert(at_threshold == Classification::Priced { monthly_savings: 1_460 });
    let below_threshold = threshold_classification(1_459, 1_460);
    assert(below_threshold == Classification::BelowThreshold { delta: 1_459 });
    let retained = evidence(ResourceKind::LambdaFunction, Some(2), Some(5), Some(0), None, 6);
    let retained_result = classify(CheckId::IdleProvisionedConcurrency, retained, policy(), rate());
    assert(retained_result == Classification::NotEligible) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_level_product_spec);
        reveal(decision::checked_rate_delta_spec);
    }
}

exec fn main() {
}

} // verus!
#[cfg(not(inventory_verus))]
fn main() {}
