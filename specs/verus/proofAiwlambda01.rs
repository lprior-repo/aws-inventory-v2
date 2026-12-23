#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda01/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use decision::*;

exec fn rate() -> (result: ResolvedRate) {
    ResolvedRate::from_published_quote(2_500, 128, [4u8; 32], [5u8; 32])
}

exec fn evidence(
    check: CheckId,
    provisioned: i128,
    invocations: Option<i128>,
    peak: Option<i128>,
    metered_gb_seconds: i128,
    required_floor_excluded: bool,
) -> (result: LambdaEvidence) {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        required_floor_excluded: Some(required_floor_excluded),
        lookback_hours: Some(720),
        observed_invocations: invocations,
        observed_peak_concurrency: peak,
        memory_mib: Some(128),
        metered_gb_seconds: Some(metered_gb_seconds),
        region_digest: Some([4u8; 32]),
        deployed_resource_digest: Some([6u8; 32]),
    }
}

exec fn idle_exact_metered_quantity() {
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 3_240_000, false),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::Priced { monthly_savings: 8_100_000_000 });
}

exec fn idle_requires_zero_invocations() {
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        evidence(CheckId::IdleProvisionedConcurrency, 10, Some(1), None, 3_240_000, false),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::NotEligible);
}

exec fn excess_uses_two_unit_minimum_without_invocation_evidence() {
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(8), 648_000, false),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::Priced { monthly_savings: 1_620_000_000 });
}

exec fn one_unit_spare_is_not_eligible() {
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(9), 450, false),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::NotEligible);
}

exec fn required_floor_is_never_priced() {
    let result = classify(
        CheckId::ExcessProvisionedConcurrency,
        evidence(CheckId::ExcessProvisionedConcurrency, 10, None, Some(8), 648_000, true),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::NotEligible);
}

exec fn incomplete_period_is_not_assessed() {
    let mut item = evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 3_240_000, false);
    item.lookback_hours = Some(719);
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        item,
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteScope));
}

exec fn no_unstated_savings_floor() {
    let result = classify(
        CheckId::IdleProvisionedConcurrency,
        evidence(CheckId::IdleProvisionedConcurrency, 10, Some(0), None, 1, false),
        LambdaPolicy::default_policy(),
        rate(),
    );
    assert(result == Classification::Priced { monthly_savings: 2_500 });
}

}

#[cfg(not(inventory_verus))]
fn main() {}
