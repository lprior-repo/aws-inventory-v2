#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::cur_line::{
    CurParseError, RawCurLine, parse_cur_line, sum_cur_amounts,
};
use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, MAX_DECIMAL_BYTES, Money, PriceDate, PriceError, Rate, Unit,
    UsageQuantity, add_money, parse_decimal, price_quantity,
};
use proptest::prelude::*;

#[path = "aip01/tiers.rs"]
mod tiers;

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
fn parsed_decimal_addition_matches_parsed_total() {
    let left = parse_decimal("0.1");
    let right = parse_decimal("0.2");
    let total = parse_decimal("0.3");
    assert_eq!(
        left.and_then(|item_left| right
            .and_then(|item_right| total.map(|item_total| (item_left, item_right, item_total)))),
        Ok((
            DecimalScaled::from_scaled(1_000_000_000),
            DecimalScaled::from_scaled(2_000_000_000),
            DecimalScaled::from_scaled(3_000_000_000),
        ))
    );
    if let (Ok(resolved_left), Ok(resolved_right), Ok(resolved_total)) = (left, right, total) {
        assert_eq!(
            add_money(
                Money::new(resolved_left.scaled_units(), Currency::USD),
                Money::new(resolved_right.scaled_units(), Currency::USD),
            ),
            Ok(Money::new(resolved_total.scaled_units(), Currency::USD))
        );
    }
}

#[test]
fn negative_decimal_credits_remain_negative() {
    assert_eq!(
        parse_decimal("-1.0000000000"),
        Ok(DecimalScaled::from_scaled(-10_000_000_000))
    );
    assert_eq!(
        parse_decimal("-0.0000000001"),
        Ok(DecimalScaled::from_scaled(-1))
    );
    assert_eq!(
        parse_decimal("-0.0000000000"),
        Ok(DecimalScaled::from_scaled(0))
    );
    assert_eq!(parse_decimal("-0.00000000001"), Err(PriceError::TooPrecise));
}

#[test]
fn excess_precision_is_rejected_without_rounding() {
    assert_eq!(parse_decimal("0.12345678901"), Err(PriceError::TooPrecise));
}

#[test]
fn malformed_decimal_is_rejected() {
    for text in [
        "1.2.3",
        "0.1234567890x",
        "0.12345678901x",
        "-.12345678901",
        "9999999999999999999999999999999999999999x",
    ] {
        assert_eq!(
            parse_decimal(text),
            Err(PriceError::InvalidDecimal),
            "{text}"
        );
    }
}

#[test]
fn signed_decimal_boundaries_parse_exactly() {
    assert_eq!(
        parse_decimal("17014118346046923173168730371.5884105727").map(|value| value.scaled_units()),
        Ok(i128::MAX),
    );
    assert_eq!(
        parse_decimal("-17014118346046923173168730371.5884105728")
            .map(|value| value.scaled_units()),
        Ok(i128::MIN),
    );
}

#[test]
fn decimal_outside_signed_range_returns_overflow() {
    assert_eq!(
        parse_decimal("17014118346046923173168730371.5884105728"),
        Err(PriceError::Overflow),
    );
    assert_eq!(
        parse_decimal("-17014118346046923173168730371.5884105729"),
        Err(PriceError::Overflow),
    );
}

#[test]
fn adding_one_scaled_unit_past_either_signed_bound_returns_overflow() {
    let currency = Currency::USD;
    for (edge, delta) in [(i128::MAX, 1), (i128::MIN, -1)] {
        assert_eq!(
            add_money(Money::new(edge, currency), Money::new(delta, currency)),
            Err(PriceError::Overflow),
        );
    }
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
#[test]
fn parsed_rate_and_usage_are_priced_exactly_with_date_preserved() -> Result<(), PriceError> {
    let date = PriceDate::parse("2026-01-31")?;
    assert_eq!((date.year(), date.month(), date.day()), (2026, 1, 31));
    let rate_amount = parse_decimal("0.1000000000")?;
    let quantity_amount = parse_decimal("3.0000000000")?;
    let rate = Rate::new(
        Money::new(rate_amount.scaled_units(), Currency::USD),
        Unit::Hours,
        date,
    );
    let quantity = UsageQuantity::new(Unit::Hours, quantity_amount)?;
    let priced = price_quantity(rate, quantity);
    assert_eq!(
        priced.map(|item_priced| (item_priced.amount(), item_priced.rate_date())),
        Ok((Money::new(3_000_000_000, Currency::USD), date))
    );
    Ok(())
}

#[test]
fn euro_credit_keeps_the_original_rate_date() -> Result<(), PriceError> {
    let date = PriceDate::new(2028, 2, 29)?;
    for unit in [Unit::Hours, Unit::Bytes] {
        let rate = Rate::new(Money::new(-6, Currency::EUR), unit, date);
        let quantity = UsageQuantity::new(unit, parse_decimal("1.5")?)?;
        let priced = price_quantity(rate, quantity)?;
        assert_eq!(priced.amount(), Money::new(-9, Currency::EUR));
        assert_eq!(priced.rate_date(), date);
        assert_eq!(priced.unit(), unit);
    }
    Ok(())
}

#[test]
fn pricing_rejects_wrong_unit_instead_of_coercing() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 1)?;
    let rate = Rate::new(Money::new(1_000_000_000, Currency::USD), Unit::Hours, date);
    let quantity = UsageQuantity::new(Unit::Bytes, DecimalScaled::from_scaled(1_000_000_000))?;
    assert_eq!(
        price_quantity(rate, quantity),
        Err(PriceError::UnitMismatch)
    );
    Ok(())
}

#[test]
fn pricing_neither_rounds_subscale_amounts_nor_wraps_overflow() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 1)?;
    let rate = |units| Rate::new(Money::new(units, Currency::USD), Unit::Hours, date);
    let half = UsageQuantity::new(Unit::Hours, parse_decimal("0.5")?)?;
    assert_eq!(price_quantity(rate(2), half)?.amount().scaled_units(), 1);
    assert_eq!(
        price_quantity(rate(1), half),
        Err(PriceError::InexactAmount)
    );
    let two = UsageQuantity::new(Unit::Hours, parse_decimal("2")?)?;
    assert_eq!(
        price_quantity(rate(i128::MAX), two),
        Err(PriceError::Overflow)
    );
    assert_eq!(
        price_quantity(rate(i128::MIN), two),
        Err(PriceError::Overflow)
    );
    Ok(())
}

#[test]
fn decimal_text_rejects_inputs_over_the_bounded_byte_limit() {
    let at_limit = format!("{}1", "0".repeat(MAX_DECIMAL_BYTES - 1));
    assert_eq!(at_limit.len(), MAX_DECIMAL_BYTES);
    assert_eq!(
        parse_decimal(&at_limit).map(DecimalScaled::scaled_units),
        Ok(10_000_000_000),
    );
    let over_limit = format!("{}1", "0".repeat(MAX_DECIMAL_BYTES));
    assert_eq!(over_limit.len(), MAX_DECIMAL_BYTES + 1);
    assert_eq!(parse_decimal(&over_limit), Err(PriceError::DecimalTooLong));
}

#[test]
fn price_date_rejects_oversized_text_before_parsing() {
    assert_eq!(PriceDate::parse("2026-01-01"), PriceDate::new(2026, 1, 1),);
    assert_eq!(
        PriceDate::parse("2026-01-010"),
        Err(PriceError::InvalidDate),
    );
    let oversized = format!("2026-01-01{}", "0".repeat(128));
    assert_eq!(PriceDate::parse(&oversized), Err(PriceError::InvalidDate));
}

#[test]
fn cur_rows_preserve_exact_currency_and_reject_overflow_after_success()
-> Result<(), inventory_assessment::finance::cur_line::CurParseError> {
    let oversized_amount = "0".repeat(MAX_DECIMAL_BYTES + 1);
    let oversized = RawCurLine {
        payer_account: "111122223333",
        usage_account: Some("444455556666"),
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "EUR",
        amount: Some(&oversized_amount),
        resource_id: None,
    };
    assert_eq!(
        parse_cur_line(&oversized),
        Err(
            inventory_assessment::finance::cur_line::CurParseError::FieldTooLong(
                inventory_assessment::finance::cur_line::CurField::Amount
            )
        ),
    );

    let at_limit_amount = format!("{}1", "0".repeat(MAX_DECIMAL_BYTES - 1));
    let at_limit = RawCurLine {
        amount: Some(&at_limit_amount),
        ..oversized
    };
    assert_eq!(
        parse_cur_line(&at_limit).map(|line| line.amount()),
        Ok(Money::new(10_000_000_000, Currency::EUR)),
    );

    let left = RawCurLine {
        payer_account: "111122223333",
        usage_account: Some("444455556666"),
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "EUR",
        amount: Some("0.1"),
        resource_id: None,
    };
    let right = RawCurLine {
        amount: Some("0.2"),
        ..left
    };
    let max = RawCurLine {
        amount: Some("17014118346046923173168730371.5884105727"),
        ..left
    };
    let one_unit = RawCurLine {
        amount: Some("0.0000000001"),
        ..left
    };
    let negative_credit = RawCurLine {
        amount: Some("-0.0000000001"),
        ..left
    };
    let yen = parse_cur_line(&RawCurLine {
        currency: "JPY",
        ..left
    })?
    .amount();
    let credit = parse_cur_line(&RawCurLine {
        currency: "JPY",
        ..negative_credit
    })?
    .amount();
    assert_eq!(
        add_money(yen, credit).map(|net| (net.currency().code(), net.scaled_units())),
        Ok((*b"JPY", 999_999_999))
    );

    let expected = Ok(Some(Money::new(3_000_000_000, Currency::EUR)));
    for _ in 0..2 {
        assert_eq!(sum_cur_amounts(&[left, right]), expected);
    }
    assert_eq!(
        sum_cur_amounts(&[max, one_unit]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow))
    );
    assert_eq!(sum_cur_amounts(&[left, right]), expected);
    assert_eq!(
        parse_cur_line(&negative_credit)?.amount(),
        Money::new(-1, Currency::EUR)
    );
    Ok(())
}

#[test]
fn pricing_rescales_representable_products_without_intermediate_overflow() -> Result<(), PriceError>
{
    let date = PriceDate::new(2026, 1, 1)?;
    let half = UsageQuantity::new(Unit::Hours, parse_decimal("0.5")?)?;
    let one = UsageQuantity::new(Unit::Hours, parse_decimal("1")?)?;
    let rate = |units| Rate::new(Money::new(units, Currency::USD), Unit::Hours, date);
    assert_eq!(
        price_quantity(rate(i128::MAX), one)?.amount(),
        Money::new(i128::MAX, Currency::USD),
    );
    assert_eq!(
        price_quantity(rate(i128::MIN), one)?.amount(),
        Money::new(i128::MIN, Currency::USD),
    );
    assert_eq!(
        price_quantity(rate(i128::MAX - 1), half)?.amount(),
        Money::new((i128::MAX - 1) / 2, Currency::USD),
    );
    assert_eq!(
        price_quantity(rate(i128::MIN), half)?.amount(),
        Money::new(i128::MIN / 2, Currency::USD),
    );
    let three_halves = UsageQuantity::new(Unit::Hours, parse_decimal("1.5")?)?;
    let fractional = UsageQuantity::new(Unit::Hours, parse_decimal("0.1234567891")?)?;
    assert_eq!(
        price_quantity(rate(-1_000_000_000), fractional),
        Err(PriceError::InexactAmount),
    );
    let base = (i128::MAX / 4) - 1;
    assert_eq!(
        price_quantity(rate(-base), three_halves)?.amount(),
        Money::new(-base - base / 2, Currency::USD),
    );
    assert_eq!(
        price_quantity(rate(i128::MAX), three_halves),
        Err(PriceError::InexactAmount),
    );
    assert_eq!(
        price_quantity(rate(i128::MIN), three_halves),
        Err(PriceError::Overflow),
    );
    Ok(())
}

#[test]
fn price_date_rejects_impossible_gregorian_dates() {
    for invalid in [
        "1900-02-29",
        "2025-02-29",
        "2100-02-29",
        "2026-04-31",
        "0000-01-01",
    ] {
        assert_eq!(
            PriceDate::parse(invalid),
            Err(PriceError::InvalidDate),
            "{invalid}"
        );
    }
    for year in [2000, 2024, 2400] {
        let date = PriceDate::parse(&format!("{year}-02-29"));
        assert_eq!(
            date.map(|d| (d.year(), d.month(), d.day())),
            Ok((year, 2, 29))
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]
    #[test]
    fn decimal_parser_matches_signed_scale_ten_oracle(scaled in -1_000_000_000_000_i64..=1_000_000_000_000_i64) {
        let magnitude = scaled.unsigned_abs();
        let sign = if scaled < 0 { "-" } else { "" };
        let whole = magnitude / 10_000_000_000;
        let fraction = magnitude % 10_000_000_000;
        let text = format!("{sign}{whole}.{fraction:010}");
        prop_assert_eq!(parse_decimal(&text).map(DecimalScaled::scaled_units), Ok(i128::from(scaled)));
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]
    #[test]
    fn checked_addition_matches_integer_oracle(left in -1_000_000_000_000_i64..=1_000_000_000_000_i64, right in -1_000_000_000_000_i64..=1_000_000_000_000_i64) {
        let currency = Currency::USD;
        let result = add_money(Money::new(i128::from(left), currency), Money::new(i128::from(right), currency));
        prop_assert_eq!(result.map(Money::scaled_units), Ok(i128::from(left) + i128::from(right)));
    }
}
