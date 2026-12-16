use inventory_assessment::finance::cur_line::{
    CurField, CurParseError, RawCurLine, parse_cur_line,
};
use inventory_assessment::prices::p01::{PriceError, parse_decimal};
use proptest::prelude::*;

#[test]
fn valid_cur_line_preserves_required_fields_exact_amount_and_absent_resource() {
    let raw = RawCurLine {
        payer_account: "P",
        usage_account: "U",
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("1.2300000000"),
        resource_id: None,
    };
    let result = parse_cur_line(&raw).map(|line| {
        (
            line.payer_account(),
            line.usage_account(),
            line.region(),
            line.service(),
            line.usage(),
            line.period(),
            line.amount().scaled_units(),
            line.amount().currency().code(),
            line.resource_id(),
        )
    });
    assert_eq!(
        result,
        Ok((
            "P",
            "U",
            "us-east-1",
            "EC2",
            "BoxUsage",
            "2026-01",
            12_300_000_000,
            *b"USD",
            None,
        )),
    );
}

#[test]
fn missing_amount_is_rejected_after_a_successful_parse() {
    let valid = RawCurLine {
        payer_account: "P",
        usage_account: "U",
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("1.2300000000"),
        resource_id: None,
    };
    assert_eq!(parse_cur_line(&valid).map(|_| ()), Ok(()));
    let missing = RawCurLine {
        amount: None,
        ..valid
    };
    assert_eq!(
        parse_cur_line(&missing),
        Err(CurParseError::MissingField(CurField::Amount)),
    );
}

#[test]
fn malformed_amount_is_rejected_instead_of_becoming_zero() {
    let raw = RawCurLine {
        payer_account: "P",
        usage_account: "U",
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("not-money"),
        resource_id: Some("i-0123"),
    };
    assert_eq!(
        parse_cur_line(&raw),
        Err(CurParseError::InvalidAmount(PriceError::InvalidDecimal)),
    );
}

#[test]
fn overprecision_is_rejected_without_rounding() {
    let raw = RawCurLine {
        payer_account: "P",
        usage_account: "U",
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("1.12345678901"),
        resource_id: None,
    };
    assert_eq!(
        parse_cur_line(&raw),
        Err(CurParseError::InvalidAmount(PriceError::TooPrecise)),
    );
}

proptest! {
    #[test]
    fn accepted_cur_amount_has_exact_shared_decimal_value(value in -1_000_000_i64..=1_000_000_i64) {
        let text = format!("{value}.0000000000");
        let raw = RawCurLine {
            payer_account: "P",
            usage_account: "U",
            service: "EC2",
            period: "2026-01",
            currency: "USD",
            amount: Some(&text),
            resource_id: None,
        };
        let line = parse_cur_line(&raw);
        let expected = parse_decimal(&text).map(|decimal| decimal.scaled_units());
        prop_assert_eq!(line.map(|line| line.amount().scaled_units()), expected);
    }
}
