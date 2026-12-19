#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::finance::cur_line::{
    CurField, CurParseError, MAX_AMOUNT_BYTES, MAX_IDENTITY_BYTES, RawCurLine, parse_cur_line,
};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, MAX_CUR2_AMOUNT_BYTES,
    adapt_cur2_rows,
};
use inventory_assessment::prices::p01::{
    DecimalScaled, MAX_DECIMAL_BYTES, Money, PriceDate, PriceError, Rate, Unit, UsageQuantity,
    add_money, parse_decimal, price_quantity,
};
use libfuzzer_sys::fuzz_target;

#[path = "billing/period.rs"]
mod period;

fn expected_decimal_units(input: &str) -> Option<i128> {
    if input.len() > MAX_DECIMAL_BYTES {
        return None;
    }
    let (sign, digits) = match input.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, input.strip_prefix('+').unwrap_or(input)),
    };
    let (whole, fraction) = match digits.split_once('.') {
        Some((_, "")) => return None,
        Some(parts) => parts,
        None => (digits, ""),
    };
    if whole.is_empty() {
        return None;
    }
    let padding = 10_u32.checked_sub(u32::try_from(fraction.len()).ok()?)?;
    let least_place = sign * 10_i128.pow(padding);
    fraction
        .bytes()
        .rev()
        .chain(whole.bytes().rev())
        .try_fold((0_i128, Some(least_place)), |(units, place), byte| {
            let digit = char::from(byte).to_digit(10)?;
            let units = if digit == 0 {
                units
            } else {
                units.checked_add(place?.checked_mul(i128::from(digit))?)?
            };
            Some((units, place.and_then(|place| place.checked_mul(10))))
        })
        .map(|(units, _)| units)
}

fn price_at(amount: Money, date: PriceDate) {
    let rate = Rate::new(amount, Unit::Hours, date);
    for (units, scale) in [(0_i128, 0_i128), (1, 10_000_000_000), (2, 20_000_000_000)] {
        let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(scale));
        let priced = quantity.and_then(|q| price_quantity(rate, q));
        let expected = amount
            .scaled_units()
            .checked_mul(units)
            .map(|value| (value, amount.currency(), date))
            .ok_or(PriceError::Overflow);
        assert_eq!(
            priced.map(|p| (
                p.amount().scaled_units(),
                p.amount().currency(),
                p.rate_date()
            )),
            expected
        );
    }
}

fn check_half_prices(amount: Money, date: PriceDate) {
    let unit = Unit::Hours;
    let quantity = UsageQuantity::new(unit, DecimalScaled::from_scaled(5_000_000_000));
    let half = (amount.scaled_units() / 4).abs() + 1;
    let even = half * 2;
    for (units, expected) in [
        (even, Ok(half)),
        (-even, Ok(-half)),
        (even + 1, Err(PriceError::InexactAmount)),
        (-even - 1, Err(PriceError::InexactAmount)),
    ] {
        let rate = Rate::new(Money::new(units, amount.currency()), unit, date);
        let priced = quantity.and_then(|q| price_quantity(rate, q));
        assert_eq!(
            priced.map(|p| (
                p.amount().scaled_units(),
                p.amount().currency(),
                p.rate_date()
            )),
            expected.map(|units| (units, amount.currency(), date)),
        );
    }
}

fn check_row(raw: &RawCurLine<'_>) {
    let result = parse_cur_line(raw);
    if raw.amount.is_none() {
        assert!(result.is_err());
    }
    if let Ok(line) = result {
        assert_eq!(
            raw.amount.and_then(expected_decimal_units),
            Some(line.amount().scaled_units()),
        );
        let period = line.billing_period();
        let date = PriceDate::new(period.year(), period.month(), 1);
        assert!(date.is_ok());
        if let Ok(date) = date {
            price_at(line.amount(), date);
            check_half_prices(line.amount(), date);
        }
        let amount = raw
            .amount
            .map_or(Err(PriceError::InvalidDecimal), parse_decimal);
        assert_eq!(
            amount.map(DecimalScaled::scaled_units),
            Ok(line.amount().scaled_units())
        );
        assert_eq!(line.payer_account(), raw.payer_account);
        assert_eq!(line.usage_account(), raw.usage_account);
        assert_eq!(line.region(), raw.region);
        assert_eq!(line.service(), raw.service);
        assert_eq!(line.usage(), raw.usage);
        assert_eq!(line.period(), raw.period);
        assert_eq!(line.resource_id(), raw.resource_id);
        assert!(line.billing_period().year() >= 1);
        assert!((1..=12).contains(&line.billing_period().month()));
        let sum = add_money(line.amount(), line.amount());
        let expected = line
            .amount()
            .scaled_units()
            .checked_add(line.amount().scaled_units())
            .map(|value| (value, line.amount().currency().code()))
            .ok_or(PriceError::Overflow);
        assert_eq!(
            sum.map(|value| (value.scaled_units(), value.currency().code())),
            expected
        );
    }
}

fuzz_target!(|input: &str| {
    period::check(input);
    let standard = RawCurLine {
        payer_account: "111122223333",
        usage_account: Some("444455556666"),
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some(input),
        resource_id: None,
    };
    let parsed = parse_cur_line(&standard);
    if input.len() > MAX_DECIMAL_BYTES {
        assert_eq!(parse_decimal(input), Err(PriceError::DecimalTooLong));
    }
    if input.is_empty() {
        assert_eq!(parsed, Err(CurParseError::EmptyField(CurField::Amount)));
    } else if input.len() > MAX_AMOUNT_BYTES {
        assert_eq!(parsed, Err(CurParseError::FieldTooLong(CurField::Amount)));
    } else {
        match parse_decimal(input) {
            Ok(decimal) => assert_eq!(
                parsed.map(|line| line.amount().scaled_units()),
                Ok(decimal.scaled_units()),
            ),
            Err(error) => {
                assert_eq!(parsed, Err(CurParseError::InvalidAmount(error)));
                assert_eq!(expected_decimal_units(input), None);
            }
        }
    }
    check_row(&standard);

    let resource = RawCurLine {
        resource_id: Some(input),
        amount: Some("0.1"),
        ..standard
    };
    let expected = if input.is_empty() {
        Err(CurParseError::EmptyField(CurField::ResourceId))
    } else if input.len() > MAX_IDENTITY_BYTES {
        Err(CurParseError::FieldTooLong(CurField::ResourceId))
    } else if input.trim().is_empty() || input.chars().any(char::is_control) {
        Err(CurParseError::InvalidIdentity(CurField::ResourceId))
    } else {
        Ok(Some(input))
    };
    assert_eq!(
        parse_cur_line(&resource).map(|line| line.resource_id()),
        expected
    );

    let missing = RawCurLine {
        amount: None,
        ..standard
    };
    assert_eq!(
        parse_cur_line(&missing),
        Err(CurParseError::MissingField(CurField::Amount))
    );

    if let Some(fields) = input.strip_prefix("CUR\0") {
        let mut fields = fields.splitn(9, '\0');
        let payer_account = fields.next().map_or("", |field| field);
        let usage_account = fields.next().map_or("", |field| field);
        let region = fields.next().map_or("", |field| field);
        let service = fields.next().map_or("", |field| field);
        let usage = fields.next().map_or("", |field| field);
        let period = fields.next().map_or("", |field| field);
        let currency = fields.next().map_or("", |field| field);
        let amount = fields.next();
        let resource_id = fields.next();
        let arbitrary = RawCurLine {
            payer_account,
            usage_account,
            region,
            service,
            usage,
            period,
            currency,
            amount,
            resource_id,
        };
        check_row(&arbitrary);
    }
});
