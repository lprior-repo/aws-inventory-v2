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

spec fn price_source_digest_spec() -> [u8; 32] {
    [
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
        5u8,
    ]
}

exec fn price_source_digest() -> (result: [u8; 32])
    ensures
        result == price_source_digest_spec(),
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
    [
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
        4u8,
    ]
}

exec fn region_digest() -> (result: [u8; 32])
    ensures
        result == region_digest_spec(),
{
    [4u8;32]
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
    deployed_digest: [u8; 32],
) -> (result: LambdaEvidence)
    ensures
        result.resource_kind == kind && result.provisioned_concurrency == provisioned
            && result.lookback_hours == hours && result.observed_invocations == invocations
            && result.observed_peak_concurrency == peak && result.memory_mib == Some(128)
            && result.region_digest == Some(region_digest_spec()) && result.deployed_resource_digest
            == Some(deployed_digest) && result.age_days == age,
{
    let region: [u8; 32] = region_digest();
    LambdaEvidence {
        resource_kind: kind,
        provisioned_concurrency: provisioned,
        lookback_hours: hours,
        observed_invocations: invocations,
        observed_peak_concurrency: peak,
        memory_mib: Some(128),
        region_digest: Some(region),
        deployed_resource_digest: Some(deployed_digest),
        age_days: age,
    }
}

exec fn rate() -> (result: ResolvedRate)
    ensures
        resolved_rate_spec(result) == Some(1_125_000),
        result.usd_micros_per_concurrency_hour == Some(1_125_000),
        result.memory_mib == Some(128),
        result.region_digest == Some(region_digest_spec()),
{
    let hourly_rate = decision::rate_micros_per_concurrency_hour(25_000_000, 128);
    let expected_hourly_rate = Some(1_125_000i128);
    assert(hourly_rate == expected_hourly_rate);
    let memory = 128i128;
    let region = region_digest();
    let source = price_source_digest();
    let result = ResolvedRate::from_published_quote(hourly_rate.unwrap(), memory, region, source);
    assert(result.memory_mib == Some(memory));
    assert(result.region_digest == Some(region));
    let resolved_result = decision::resolved_rate(result);
    let expected_resolved = Some(1_125_000i128);
    assert(resolved_result == expected_resolved);
    proof! {
        assert(resolved_rate_spec(result) == Some(1_125_000i128));
    }
    result
}

exec fn idle_priced_only(
    resource_digest: [u8; 32],
    evidence_digest: [u8; 32],
    other_digest: [u8; 32],
)
    requires
        evidence_digest != other_digest && resource_digest != other_digest,
{
    let idle = evidence(
        ResourceKind::LambdaFunction,
        Some(10),
        Some(744),
        Some(0),
        None,
        14,
        evidence_digest,
    );
    let configured_policy = policy();
    let configured_rate = rate();
    let resolved_result = decision::resolved_rate(configured_rate);
    assert(resolved_result == Some(1_125_000i128));
    let invalid_rate = decision::rate_is_invalid(configured_rate, idle);
    assert(!invalid_rate) by {
        reveal(decision::rate_invalid_spec);
        reveal(decision::resolved_rate_spec);
    }
    let identity_matches = deployed_identity_matches(idle, resource_digest);
    assert(identity_matches == (evidence_digest == resource_digest));
    let other_identity_matches = deployed_identity_matches(idle, other_digest);
    assert(!other_identity_matches);
    let result = classify_bound_resource(
        CheckId::IdleProvisionedConcurrency,
        idle,
        configured_policy,
        configured_rate,
        resource_digest,
    );
    let classification = result.0;
    let binding_matches = result.1;
    let expected_idle = Classification::Priced { monthly_savings: 8_212_500_000 };
    assert(binding_matches == identity_matches);
    if identity_matches {
        assert(result.0 == expected_idle) by {
            reveal(decision::classify_bound_spec);
            reveal(decision::classify_spec);
            reveal(decision::classify_idle_spec);
            reveal(decision::priced_gate_spec);
            reveal(decision::checked_level_product_spec);
            reveal(decision::checked_rate_delta_spec);
            reveal(decision::threshold_classification_spec);
        }
    } else {
        assert(classification == Classification::NotAssessed(NotAssessedReason::InvalidBinding))
            by {
            reveal(decision::classify_bound_spec);
            reveal(decision::classify_spec);
            reveal(decision::classify_idle_spec);
            reveal(decision::priced_gate_spec);
            reveal(decision::checked_level_product_spec);
            reveal(decision::checked_rate_delta_spec);
            reveal(decision::threshold_classification_spec);
        }
    }
    let wrong_bound = classify_bound_resource(
        CheckId::IdleProvisionedConcurrency,
        idle,
        configured_policy,
        configured_rate,
        other_digest,
    );
    let wrong_binding = wrong_bound.0;
    let binding_matches = wrong_bound.1;
    assert(!binding_matches);
    let expected_wrong_binding = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
    assert(wrong_binding == expected_wrong_binding) by {
        reveal(decision::classify_bound_spec);
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_excess_product_spec);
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
    let forged_authority = ResolvedRate::for_memory(
        Some(1i128),
        Some(128),
        Some(region_digest()),
        None,
    );
    let configured_policy = policy();
    let forged_resolved = decision::resolved_rate(forged_authority);
    assert(forged_resolved.is_none());
    let forged_invalid = decision::rate_is_invalid(forged_authority, idle);
    assert(forged_invalid) by {
        reveal(decision::rate_invalid_spec);
        reveal(decision::resolved_rate_spec);
    }
    assert(decision::rate_invalid_spec(forged_authority, idle));
    let forged_result = classify(
        CheckId::IdleProvisionedConcurrency,
        idle,
        configured_policy,
        forged_authority,
    );
    let expected_forged = Classification::NotAssessed(NotAssessedReason::InvalidRate);
    assert(forged_result == expected_forged) by {
        decision::invalid_rate_classification(
            CheckId::IdleProvisionedConcurrency,
            idle,
            configured_policy,
            forged_authority,
        );
    }
    let caller_resolved = decision::resolved_rate(caller_minted);
    assert(caller_resolved.is_none());
    let caller_rate_invalid = decision::rate_is_invalid(caller_minted, idle);
    assert(caller_rate_invalid) by {
        reveal(decision::rate_invalid_spec);
        reveal(decision::resolved_rate_spec);
    }
    assert(decision::rate_invalid_spec(caller_minted, idle));
    let forged_result = classify(
        CheckId::IdleProvisionedConcurrency,
        idle,
        configured_policy,
        caller_minted,
    );
    let caller_result_invalid = decision::rate_is_invalid(caller_minted, idle);
    assert(caller_result_invalid);
    assert(forged_result == Classification::NotAssessed(NotAssessedReason::InvalidRate)) by {
        decision::invalid_rate_classification(
            CheckId::IdleProvisionedConcurrency,
            idle,
            configured_policy,
            caller_minted,
        );
    }
    let mut idle_with_peak = idle;
    idle_with_peak.observed_peak_concurrency = Some(0);
    let other = classify(CheckId::ExcessProvisionedConcurrency, idle_with_peak, policy(), rate());
    assert(other == Classification::NotEligible);
}

exec fn excess_priced_only(
    resource_digest: [u8; 32],
    evidence_digest: [u8; 32],
    other_digest: [u8; 32],
)
    requires
        evidence_digest != other_digest && resource_digest != other_digest,
{
    let excess = evidence(
        ResourceKind::LambdaFunction,
        Some(10),
        Some(744),
        Some(120),
        Some(3),
        14,
        evidence_digest,
    );
    let configured_policy = policy();
    let configured_rate = rate();
    let resolved_result = decision::resolved_rate(configured_rate);
    assert(resolved_result == Some(1_125_000i128));
    let invalid_rate = decision::rate_is_invalid(configured_rate, excess);
    assert(!invalid_rate) by {
        reveal(decision::rate_invalid_spec);
        reveal(decision::resolved_rate_spec);
    }
    let identity_matches = deployed_identity_matches(excess, resource_digest);
    assert(identity_matches == (evidence_digest == resource_digest));
    let other_identity_matches = deployed_identity_matches(excess, other_digest);
    assert(!other_identity_matches);
    let result = classify_bound_resource(
        CheckId::ExcessProvisionedConcurrency,
        excess,
        configured_policy,
        configured_rate,
        resource_digest,
    );
    let classification = result.0;
    let binding_matches = result.1;
    let expected_excess = Classification::Priced { monthly_savings: 5_748_750_000 };
    assert(binding_matches == identity_matches);
    if identity_matches {
        assert(result.0 == expected_excess) by {
            reveal(decision::classify_bound_spec);
            reveal(decision::classify_spec);
            reveal(decision::classify_excess_spec);
            reveal(decision::checked_excess_product_spec);
            reveal(decision::checked_level_product_spec);
            reveal(decision::checked_rate_delta_spec);
            reveal(decision::threshold_classification_spec);
        }
    } else {
        assert(classification == Classification::NotAssessed(NotAssessedReason::InvalidBinding))
            by {
            reveal(decision::classify_bound_spec);
            reveal(decision::classify_spec);
            reveal(decision::classify_excess_spec);
            reveal(decision::checked_excess_product_spec);
            reveal(decision::checked_level_product_spec);
            reveal(decision::checked_rate_delta_spec);
            reveal(decision::threshold_classification_spec);
        }
    }
    let wrong_bound = classify_bound_resource(
        CheckId::ExcessProvisionedConcurrency,
        excess,
        configured_policy,
        configured_rate,
        other_digest,
    );
    let wrong_binding = wrong_bound.0;
    let binding_matches = wrong_bound.1;
    assert(!binding_matches);
    let expected_wrong_binding = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
    assert(wrong_binding == expected_wrong_binding) by {
        reveal(decision::classify_bound_spec);
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_excess_product_spec);
        reveal(decision::checked_level_product_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::threshold_classification_spec);
    }
    let mut missing_interval = excess;
    missing_interval.observed_invocations = Some(0);
    missing_interval.lookback_hours = None;
    let missing_result = classify(
        CheckId::IdleProvisionedConcurrency,
        missing_interval,
        policy(),
        rate(),
    );
    let expected_missing = Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    assert(missing_result == expected_missing) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
    }
    let recovery = classify(CheckId::ExcessProvisionedConcurrency, excess, policy(), rate());
    assert(recovery == expected_excess) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_excess_product_spec);
        reveal(decision::checked_level_product_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::threshold_classification_spec);
    }
    let other = classify(CheckId::IdleProvisionedConcurrency, excess, policy(), rate());
    assert(other == Classification::NotEligible);
}

exec fn missing_and_active_are_not_success() {
    let mut missing = evidence(
        ResourceKind::LambdaFunction,
        Some(4),
        Some(5),
        Some(0),
        Some(2),
        7,
        [0u8;32],
    );
    missing.lookback_hours = None;
    let missing_result = classify(CheckId::IdleProvisionedConcurrency, missing, policy(), rate());
    let expected_missing = Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    assert(missing_result == expected_missing) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
    }
    let mut zero = evidence(
        ResourceKind::LambdaFunction,
        Some(4),
        Some(5),
        Some(0),
        Some(2),
        7,
        [0u8;32],
    );
    let zero_result = classify(CheckId::ExcessProvisionedConcurrency, zero, policy(), rate());
    let expected_zero = Classification::NotEligible;
    assert(zero_result == expected_zero);
    let mut zero_missing_peak = evidence(
        ResourceKind::LambdaFunction,
        Some(4),
        Some(5),
        Some(1),
        None,
        7,
        [0u8;32],
    );
    let zero_missing_peak_result = classify(
        CheckId::ExcessProvisionedConcurrency,
        zero_missing_peak,
        policy(),
        rate(),
    );
    assert(zero_missing_peak_result == Classification::NotAssessed(
        NotAssessedReason::MissingPeakObservation,
    )) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
    }
    let active = evidence(
        ResourceKind::LambdaFunction,
        Some(4),
        Some(5),
        Some(12),
        Some(4),
        7,
        [0u8;32],
    );
    let active_result = classify(CheckId::ExcessProvisionedConcurrency, active, policy(), rate());
    assert(active_result == Classification::NotEligible);
    let wrong_kind = evidence(ResourceKind::Other, Some(4), Some(5), Some(0), Some(2), 7, [0u8;32]);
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
        [0u8;32],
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
    let missing_rate = ResolvedRate::unbound(Some(128));
    let complete = evidence(
        ResourceKind::LambdaFunction,
        Some(2),
        Some(5),
        Some(0),
        None,
        7,
        [0u8;32],
    );
    let missing_rate_result = classify(
        CheckId::IdleProvisionedConcurrency,
        complete,
        policy(),
        missing_rate,
    );
    assert(missing_rate_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    let mismatched_digest = other_region_digest();
    let mismatched_rate = ResolvedRate::from_published_quote(
        80_000_000i128,
        128,
        mismatched_digest,
        price_source_digest(),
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
    let mut retained = evidence(
        ResourceKind::LambdaFunction,
        Some(2),
        Some(5),
        Some(0),
        None,
        6,
        [0u8;32],
    );
    let retained_result = classify(CheckId::IdleProvisionedConcurrency, retained, policy(), rate());
    assert(retained_result == Classification::NotEligible) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_level_product_spec);
        reveal(decision::threshold_classification_spec);
        reveal(decision::checked_rate_delta_spec);
    }
}

exec fn main() {
}

} // verus!
#[cfg(not(inventory_verus))]
fn main() {}
