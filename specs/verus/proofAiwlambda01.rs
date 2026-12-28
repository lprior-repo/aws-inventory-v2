#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use decision::*;

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    decision::resolved_rate_spec(result) == Some(25_000_000),
    result.memory_mib == Some(128),
))]
exec fn rate() -> (result: ResolvedRate) {
    ResolvedRate::from_published_quote(25_000_000, 128, [4u8; 32], [5u8; 32])
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource_kind == ResourceKind::LambdaFunction,
    result.required_floor_excluded == Some(required_floor_excluded),
    result.lookback_hours == Some(720),
    result.observed_invocations == invocations,
    result.observed_peak_concurrency == peak,
    result.provisioned_concurrency == Some(provisioned),
    result.memory_mib == rate.memory_mib,
    result.metered_gb_seconds == Some(metered_gb_seconds),
    result.region_digest == rate.region_digest,
    result.deployed_resource_digest@.is_some(),
))]
exec fn evidence(
    check: CheckId,
    provisioned: i128,
    invocations: Option<i128>,
    peak: Option<i128>,
    metered_gb_seconds: i128,
    required_floor_excluded: bool,
    rate: ResolvedRate,
) -> (result: LambdaEvidence) {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        required_floor_excluded: Some(required_floor_excluded),
        lookback_hours: Some(720),
        observed_invocations: invocations,
        observed_peak_concurrency: peak,
        memory_mib: rate.memory_mib,
        metered_gb_seconds: Some(metered_gb_seconds),
        region_digest: rate.region_digest,
        deployed_resource_digest: Some([6u8; 32]),
    }
}

exec fn idle_exact_metered_quantity() {
    let quote = rate();
    let item = evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 3_240_000, false, quote);
    assert(item.resource_kind == ResourceKind::LambdaFunction);
    assert(item.deployed_resource_digest.is_some());
    assert(item.memory_mib == Some(128));
    assert(item.memory_mib == quote.memory_mib);
    assert(item.region_digest == quote.region_digest);
    assert(decision::resolved_rate_spec(quote) == Some(25_000_000));
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    assert(decision::quantities_valid_spec(item)) by {
        reveal(decision::quantities_valid_spec);
        reveal(decision::opt_nonneg_spec);
    }
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::Priced { monthly_savings: 8_100_000_000 }) by {
        assert(3_240_000i128.checked_mul(25_000_000i128) == Some(81_000_000_000_000i128));
        assert(decision::truncated_micros_spec(81_000_000_000_000i128 as int) as i128 == 8_100_000_000i128);
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::positive_pricing_classification_spec);
    }
}

exec fn idle_requires_zero_invocations() {
    let quote = rate();
    let item = evidence(CheckId::IdleProvisionedConcurrency, 10, Some(1), None, 3_240_000, false, quote);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::NotEligible);
}

exec fn excess_uses_two_unit_minimum_without_invocation_evidence() {
    let quote = rate();
    let item = evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(8), 648_000, false, quote);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::Priced { monthly_savings: 1_620_000_000 }) by {
        assert(648_000i128.checked_mul(25_000_000i128) == Some(16_200_000_000_000i128));
        assert(decision::truncated_micros_spec(16_200_000_000_000i128 as int) as i128 == 1_620_000_000i128);
        reveal(decision::classify_spec);
        reveal(decision::classify_excess_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::positive_pricing_classification_spec);
    }
}

exec fn one_unit_spare_is_not_eligible() {
    let quote = rate();
    let item = evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(9), 450, false, quote);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::NotEligible);
}

exec fn required_floor_is_never_priced() {
    let quote = rate();
    let item = evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(8), 648_000, true, quote);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::NotEligible);
}

exec fn incomplete_period_is_not_assessed() {
    let quote = rate();
    let mut item = evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 3_240_000, false, quote);
    item.lookback_hours = Some(719);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteScope)) by {
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
    }
}

exec fn no_unstated_savings_floor() {
    let quote = rate();
    let item = evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 1, false, quote);
    proof! { decision::prove_rate_valid_for_evidence(quote, item); }
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        quote,
    );
    assert(result == Classification::Priced { monthly_savings: 2_500 }) by {
        assert(1i128.checked_mul(25_000_000i128) == Some(25_000_000i128));
        assert(decision::truncated_micros_spec(25_000_000i128 as int) as i128 == 2_500i128);
        reveal(decision::classify_spec);
        reveal(decision::classify_idle_spec);
        reveal(decision::priced_gate_spec);
        reveal(decision::checked_rate_delta_spec);
        reveal(decision::positive_pricing_classification_spec);
    }
}

}

#[cfg(not(inventory_verus))]
fn main() {}
