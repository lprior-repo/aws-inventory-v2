#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::finance::cur_line::{
    CurField, CurParseError, MAX_AMOUNT_BYTES, RawCurLine, parse_cur_line,
};
use inventory_assessment::prices::p01::{
    DecimalScaled, MAX_DECIMAL_BYTES, Money, PriceDate, PriceError, Rate, Unit, UsageQuantity,
    add_money,
    parse_decimal, price_quantity,
};
use libfuzzer_sys::fuzz_target;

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

fn check_row(raw: &RawCurLine<'_>) {
    let result = parse_cur_line(raw);
    if raw.amount.is_none() {
        assert!(result.is_err());
    }
    if let Ok(line) = result {
        let period = line.billing_period();
        let date = PriceDate::new(period.year(), period.month(), 1);
        assert!(date.is_ok());
        if let Ok(date) = date {
            price_at(line.amount(), date);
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
    let standard = RawCurLine {
        payer_account: "111122223333",
        usage_account: "444455556666",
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
            Err(error) => assert_eq!(parsed, Err(CurParseError::InvalidAmount(error))),
        }
    }
    check_row(&standard);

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
