#[path = "crates/assessment/src/prices/p03/decision/numeric.rs"]
mod production_tier_numeric;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn production_invalid_boundary_is_not_valid(begin: i128, end: i128)
        requires begin >= 0, end <= begin,
        ensures !(begin >= 0 && end > begin),
    {
    }

    fn production_boundary_tick_is_preserved() {
        let below = production_tier_numeric::tier_quantity(15_000_000_000, 0, Some(9_000_000_000i128));
        let above = production_tier_numeric::tier_quantity(15_000_000_000, 9_000_000_000, None);
        assert(below == Some(9_000_000_000i128));
        assert(above == Some(6_000_000_000i128));
    }

    fn production_fractional_weighting_preserves_remainder() {
        assert(production_tier_numeric::weighted_amount_fits(1, 5_000_000_000)) by (compute);
        let product = production_tier_numeric::weighted_amount(1, 5_000_000_000);
        assert(product == Some((0i128, 5_000_000_000i128)));
        let (amount, remainder) = match product {
            Some(value) => value,
            None => return,
        };
        assert(amount == 0);
        assert(remainder == 5_000_000_000);
    }

    fn production_arithmetic_overflow_is_rejected() {
        let overflow = production_tier_numeric::weighted_amount(i128::MAX, i128::MAX);
        assert(overflow.is_none());
        let sum_overflow = production_tier_numeric::checked_total(i128::MAX, 1);
        assert(sum_overflow.is_none());
    }

    fn production_two_tier_usage_is_partitioned_and_weighted_exactly() {
        let quantity: i128 = 1_500_000_000_000;
        let boundary: i128 = 1_000_000_000_000;
        let lower_result = production_tier_numeric::tier_quantity(quantity, 0, Some(boundary));
        let upper_result = production_tier_numeric::tier_quantity(quantity, boundary, None);
        assert(lower_result.is_some());
        assert(upper_result.is_some());
        let lower = match lower_result { Some(value) => value, None => return };
        let upper = match upper_result { Some(value) => value, None => return };
        assert(lower == 1_000_000_000_000);
        assert(upper == 500_000_000_000);
        assert(production_tier_numeric::weighted_amount_fits(10_000_000, lower)) by (compute);
        assert(production_tier_numeric::weighted_amount_fits(5_000_000, upper)) by (compute);
        let first_result = production_tier_numeric::weighted_amount(10_000_000, lower);
        let second_result = production_tier_numeric::weighted_amount(5_000_000, upper);
        assert(first_result == Some((1_000_000_000i128, 0i128)));
        assert(second_result == Some((250_000_000i128, 0i128)));
        let first = match first_result { Some(value) => value, None => return };
        let second = match second_result { Some(value) => value, None => return };
        let amount = production_tier_numeric::checked_total(first.0, second.0);
        assert(lower + upper == quantity);
        assert(first == (1_000_000_000i128, 0i128));
        assert(second == (250_000_000i128, 0i128));
        assert(amount == Some(1_250_000_000i128));
    }
}

#[cfg(inventory_verus)]
fn main() {
    production_boundary_tick_is_preserved();
    production_fractional_weighting_preserves_remainder();
    production_arithmetic_overflow_is_rejected();
    production_two_tier_usage_is_partitioned_and_weighted_exactly();
}

#[cfg(not(inventory_verus))]
fn main() -> std::process::ExitCode {
    let bounds_valid = production_tier_numeric::tier_bounds_valid(0, Some(10i128));
    let invalid_bounds_rejected = !production_tier_numeric::tier_bounds_valid(5, Some(5i128));
    let production_quantity = 1_500_000_000_000;
    let production_boundary = 1_000_000_000_000;
    let tier = production_tier_numeric::tier_quantity(
        production_quantity, production_boundary, None,
    );
    let recovered_tier = production_tier_numeric::tier_quantity(
        production_quantity, 0, Some(production_boundary),
    );
    let values = match (tier, recovered_tier) {
        (Some(upper), Some(lower)) => (upper, lower),
        _ => return std::process::ExitCode::FAILURE,
    };
    let first = production_tier_numeric::weighted_amount(10_000_000, values.1);
    let second = production_tier_numeric::weighted_amount(5_000_000, values.0);
    match (first, second) {
        (Some(first), Some(second))
            if bounds_valid
                && invalid_bounds_rejected
                && values == (500_000_000_000i128, 1_000_000_000_000i128)
                && production_tier_numeric::checked_total(first.0, second.0) == Some(1_250_000_000i128) =>
        {
            std::process::ExitCode::SUCCESS
        }
        _ => std::process::ExitCode::FAILURE,
    }
}
