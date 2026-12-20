#![feature(proc_macro_hygiene)]
#![crate_type = "lib"]
#[path = "../../crates/assessment/src/prices/p03/decision/numeric.rs"]
mod p03_numeric;
#[path = "../../crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;
use vstd::prelude::*;

verus! {
    proof fn exact_weighted_amount(
        amount: Option<(i128, i128)>,
        expected_amount: i128,
        product: int,
    )
        requires amount is Some,
            amount->Some_0.0 as int * 10000000000int + amount->Some_0.1 as int == product,
            0 <= amount->Some_0.1 < 10000000000int,
            product == expected_amount as int * 10000000000int,
            expected_amount >= 0,
        ensures amount == Some((expected_amount, 0)),
    {
        let (actual_amount, actual_remainder) = match amount {
            Some(parts) => parts,
            None => (0, 0),
        };
        assert(actual_amount as int * 10000000000int + actual_remainder as int == product);
        assert(0 <= actual_remainder < 10000000000int);
        assert(actual_amount == expected_amount);
        assert(actual_remainder == 0);
        assert(amount == Some((expected_amount, 0)));
    }

    fn unknown_indexed_units_are_not_capacity() {
        let unit = p08_decision::classify_indexed_unit("Quantum");
        assert(unit == p08_decision::IndexedUnit::Other) by (compute);
        let dimension = p08_decision::dimension_for_unit(unit);
        assert(dimension == None::<p08_decision::CapacityDimension>) by (compute);
    }

    fn one_provisioned_unit_has_one_hour_quantity_and_price() {
        let quantity = p08_decision::capacity_quantity(10_000_000_000, 3_600, 1, 1);
        assert(quantity == p08_decision::capacity_quantity_spec(10_000_000_000, 3_600, 1, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        let amount = p03_numeric::weighted_amount(1_000_000_000, 10_000_000_000);
        assert(p03_numeric::weighted_amount_fits(1_000_000_000, 10_000_000_000)) by (compute);
        assert(amount is Some);
        proof {
            assert(amount->Some_0.0 as int * 10000000000int + amount->Some_0.1 as int
                == 1_000_000_000i128 as int * 10_000_000_000i128 as int);
            assert(0 <= amount->Some_0.1 < 10000000000int);
            exact_weighted_amount(
                amount,
                1_000_000_000,
                1_000_000_000i128 as int * 10_000_000_000i128 as int,
            );
        }
        assert(amount == Some((1_000_000_000i128, 0i128)));
    }

    fn two_provisioned_units_double_the_hourly_subtotal() {
        let one_quantity = p08_decision::capacity_quantity(10_000_000_000, 3_600, 1, 1);
        let two_quantity = p08_decision::capacity_quantity(20_000_000_000, 3_600, 1, 1);
        assert(one_quantity == p08_decision::capacity_quantity_spec(10_000_000_000, 3_600, 1, 1));
        assert(two_quantity == p08_decision::capacity_quantity_spec(20_000_000_000, 3_600, 1, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        assert(p08_decision::capacity_quantity_spec(20_000_000_000, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(20_000_000_000i128)) by (compute);
        let one_subtotal = p03_numeric::weighted_amount(1_000_000_000, 10_000_000_000);
        let two_subtotal = p03_numeric::weighted_amount(1_000_000_000, 20_000_000_000);
        assert(p03_numeric::weighted_amount_fits(1_000_000_000, 10_000_000_000)) by (compute);
        assert(p03_numeric::weighted_amount_fits(1_000_000_000, 20_000_000_000)) by (compute);
        assert(one_subtotal is Some);
        assert(two_subtotal is Some);
        proof {
            assert(one_subtotal->Some_0.0 as int * 10000000000int + one_subtotal->Some_0.1 as int
                == 1_000_000_000i128 as int * 10_000_000_000i128 as int);
            assert(two_subtotal->Some_0.0 as int * 10000000000int + two_subtotal->Some_0.1 as int
                == 1_000_000_000i128 as int * 20_000_000_000i128 as int);
            assert(0 <= one_subtotal->Some_0.1 < 10000000000int);
            assert(0 <= two_subtotal->Some_0.1 < 10000000000int);
            exact_weighted_amount(
                one_subtotal,
                1_000_000_000,
                1_000_000_000i128 as int * 10_000_000_000i128 as int,
            );
            exact_weighted_amount(
                two_subtotal,
                2_000_000_000,
                1_000_000_000i128 as int * 20_000_000_000i128 as int,
            );
        }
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

    fn asymmetric_u64_factors_widen_exactly_in_both_directions() {
        let numerator_wide =
            p08_decision::capacity_quantity(129_600_000i128, 1i64, u64::MAX, 3_600u64);
        assert(numerator_wide == p08_decision::capacity_quantity_spec(
            129_600_000,
            1,
            u64::MAX,
            3_600,
        ));
        assert(p08_decision::capacity_quantity_spec(129_600_000, 1, u64::MAX, 3_600)
            == Ok::<i128, p08_decision::ConversionError>(184_467_440_737_095_516_150i128))
            by (compute);
        let denominator_wide = p08_decision::capacity_quantity(
            540_000_000_000_000i128,
            1_229_782_938_247_303_441i64,
            1u64,
            u64::MAX,
        );
        assert(denominator_wide == p08_decision::capacity_quantity_spec(
            540_000_000_000_000,
            1_229_782_938_247_303_441,
            1,
            u64::MAX,
        ));
        assert(p08_decision::capacity_quantity_spec(
            540_000_000_000_000,
            1_229_782_938_247_303_441,
            1,
            u64::MAX,
        ) == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
    }

    fn main() {
    }
}
