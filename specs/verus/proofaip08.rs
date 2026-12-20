#![feature(proc_macro_hygiene)]
#![crate_type = "lib"]
#[path = "../../crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;
#[path = "../../crates/assessment/src/prices/p03/decision/numeric.rs"]
mod p03_numeric;
use vstd::prelude::*;

verus! {
    fn unknown_indexed_units_are_not_capacity() {
        let unit = p08_decision::classify_indexed_unit("Quantum");
        assert(unit == p08_decision::IndexedUnit::Other) by (compute);
        let dimension = p08_decision::dimension_for_unit(unit);
        assert(dimension == None::<p08_decision::CapacityDimension>) by (compute);
    }

    fn one_provisioned_unit_has_one_hour_quantity_and_price() {
        let quantity = p08_decision::capacity_quantity(10_000_000_000, 3_600, 1, 1);
        assert(quantity == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        let amount = p03_numeric::weighted_amount(1_000_000_000, 10_000_000_000);
        assert(amount == Some((1_000_000_000i128, 0i128))) by (compute);
    }

    fn two_provisioned_units_double_the_hourly_subtotal() {
        let one_quantity = p08_decision::capacity_quantity(10_000_000_000, 3_600, 1, 1);
        let two_quantity = p08_decision::capacity_quantity(20_000_000_000, 3_600, 1, 1);
        assert(one_quantity == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        assert(two_quantity == Ok::<i128, p08_decision::ConversionError>(20_000_000_000i128)) by (compute);
        let one_subtotal = p03_numeric::weighted_amount(1_000_000_000, 10_000_000_000);
        let two_subtotal = p03_numeric::weighted_amount(1_000_000_000, 20_000_000_000);
        let (one_amount, one_remainder) = match one_subtotal {
            Some(amount) => amount,
            None => (0, 0),
        };
        let (two_amount, two_remainder) = match two_subtotal {
            Some(amount) => amount,
            None => (0, 0),
        };
        assert(one_amount == 1_000_000_000i128);
        assert(one_remainder == 0i128);
        assert(two_amount == 2 * one_amount);
        assert(two_remainder == 2 * one_remainder);
    }

    fn main() {
    }
}
