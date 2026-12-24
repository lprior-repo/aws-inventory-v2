#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wlambda05/flux_core.rs"]
mod lambda_flux_core;

#[flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})]
pub fn architecture_share_policy(share: i128) -> bool {
    lambda_flux_core::architecture_share_valid(share)
}

#[flux::sig(fn(name_is_test: bool, invocations_90d: i128, references_complete: bool, production_reference: bool, event_source_mapping: bool) -> bool{eligible: eligible == (name_is_test && invocations_90d == 0 && references_complete && !production_reference && !event_source_mapping)})]
pub fn alias_evidence(
    name_is_test: bool,
    invocations_90d: i128,
    references_complete: bool,
    production_reference: bool,
    event_source_mapping: bool,
) -> bool {
    lambda_flux_core::alias_evidence_qualifies(
        name_is_test,
        invocations_90d,
        references_complete,
        production_reference,
        event_source_mapping,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_fraction_truncates_toward_zero() -> bool {
    lambda_flux_core::truncated_micros(-9_999) == 0
        && lambda_flux_core::truncated_micros(-10_000) == -1
}

#[flux::sig(fn() -> bool[true])]
pub fn deployed_architecture_price_delta() -> bool {
    lambda_flux_core::truncated_micros(200_i128 * 10_000 * (3 - 2)) == 200
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_ten_percent_discount_is_accepted() -> bool {
    lambda_flux_core::discount_qualified(100, 90)
}

#[flux::sig(fn() -> bool[false])]
pub fn positive_delta_below_ten_percent_is_rejected() -> bool {
    lambda_flux_core::discount_qualified(100, 91)
}

#[flux::sig(fn() -> bool[false])]
pub fn less_than_ten_percent_is_not_qualified() -> bool {
    lambda_flux_core::discount_qualified(100, 92)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_ten_percent_delta_is_accepted() -> bool {
    lambda_flux_core::discount_qualified(100, 90) && lambda_flux_core::discount_qualified(10, 8)
}

#[flux::sig(fn() -> Option<i128>)]
pub fn checked_product_of_deployed_rates() -> Option<i128> {
    lambda_flux_core::checked_product(200, 10_000)
}

#[flux::sig(fn() -> Option<i128>)]
pub fn checked_price_spread_of_deployed_rates() -> Option<i128> {
    lambda_flux_core::checked_difference(3, 2)
}
#[flux::sig(fn() -> bool[true])]
pub fn shares_at_both_bounds_are_admitted() -> bool {
    architecture_share_policy(0) && architecture_share_policy(10_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn share_above_basis_point_scale_is_rejected() -> bool {
    architecture_share_policy(10_001)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_and_adjacent_alias_boundaries() -> bool {
    alias_evidence(true, 0, true, false, false)
        && !alias_evidence(false, 0, true, false, false)
        && !alias_evidence(true, -1, true, false, false)
        && !alias_evidence(true, 1, true, false, false)
        && !alias_evidence(true, 0, false, false, false)
        && !alias_evidence(true, 0, true, true, false)
        && !alias_evidence(true, 0, true, false, true)
}

#[flux::sig(fn() -> bool[true])]
pub fn deployed_arch_classification_boundaries() -> bool {
    matches!(
        lambda_flux_core::arch_classification(200, 10_000, 100, 90),
        lambda_flux_core::Classification::Priced { .. }
    ) && matches!(
        lambda_flux_core::arch_classification(200, 10_000, 100, 91),
        lambda_flux_core::Classification::NotEligible
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn arch_classification_overflow_is_not_assessed() -> bool {
    matches!(
        lambda_flux_core::arch_classification(
            1_000_000_000_000_000_000_000_000_000_000_000_000,
            10_000,
            100,
            90
        ),
        lambda_flux_core::Classification::NotAssessed(
            lambda_flux_core::NotAssessedReason::ArithmeticOverflow
        )
    )
}
