use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceError, Unit, UsageQuantity, add_money, parse_decimal,
};
use proptest::prelude::*;

#[test]
fn exact_decimal_addition_preserves_ten_digit_scale() {
    let currency = Currency::USD;
    let left = Money::new(1_000_000_000, currency);
    let right = Money::new(2_000_000_000, currency);
    assert_eq!(
        add_money(left, right),
        Ok(Money::new(3_000_000_000, currency))
    );
}

#[test]
fn negative_decimal_credits_remain_negative() {
    assert_eq!(
        parse_decimal("-1.0000000000"),
        Ok(DecimalScaled::from_scaled(-10_000_000_000))
    );
}

#[test]
fn excess_precision_is_rejected_without_rounding() {
    assert_eq!(parse_decimal("0.12345678901"), Err(PriceError::TooPrecise));
}

#[test]
fn malformed_decimal_is_rejected() {
    assert_eq!(parse_decimal("1.2.3"), Err(PriceError::InvalidDecimal));
}

#[test]
fn signed_decimal_boundaries_parse_exactly() {
    assert_eq!(
        parse_decimal("170141183460469231731687303715.884105727").map(|value| value.scaled_units()),
        Ok(i128::MAX),
    );
    assert_eq!(
        parse_decimal("-170141183460469231731687303715.884105728")
            .map(|value| value.scaled_units()),
        Ok(i128::MIN),
    );
}

#[test]
fn decimal_outside_signed_range_returns_overflow() {
    assert_eq!(
        parse_decimal("170141183460469231731687303716"),
        Err(PriceError::Overflow),
    );
}

#[test]
fn maximum_plus_one_returns_overflow() {
    let currency = Currency::USD;
    assert_eq!(
        add_money(Money::new(i128::MAX, currency), Money::new(1, currency)),
        Err(PriceError::Overflow),
    );
}

#[test]
fn different_currency_addition_is_rejected() {
    let usd = Currency::USD;
    let eur = Currency::EUR;
    assert_eq!(
        add_money(Money::new(1, usd), Money::new(1, eur)),
        Err(PriceError::CurrencyMismatch),
    );
}

#[test]
fn negative_usage_quantity_is_rejected() {
    assert_eq!(
        UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(-1)),
        Err(PriceError::NegativeQuantity),
    );
}

proptest! {
    #[test]
    fn checked_addition_matches_integer_oracle(left in -1_000_000_000_000_i64..=1_000_000_000_000_i64, right in -1_000_000_000_000_i64..=1_000_000_000_000_i64) {
        let currency = Currency::USD;
        let result = add_money(Money::new(i128::from(left), currency), Money::new(i128::from(right), currency));
        prop_assert_eq!(result.map(Money::scaled_units), Ok(i128::from(left) + i128::from(right)));
    }
}
