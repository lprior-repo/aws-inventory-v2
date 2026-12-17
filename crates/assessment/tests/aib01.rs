use inventory_assessment::finance::cur_line::{
    CurField, CurLine, CurParseError, MAX_AMOUNT_BYTES, MAX_IDENTITY_BYTES, RawCurLine,
    parse_cur_line,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError, add_money};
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
            (line.billing_period().year(), line.billing_period().month()),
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
            (2026, 1),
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

#[test]
fn empty_and_oversized_fields_are_rejected_before_a_line_is_returned() {
    let valid = RawCurLine {
        payer_account: "P",
        usage_account: "U",
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("0.1"),
        resource_id: Some("i-1"),
    };
    let large = "a".repeat(MAX_IDENTITY_BYTES + 1);
    for input in ["", large.as_str()] {
        for (field, raw) in [
            (
                CurField::PayerAccount,
                RawCurLine {
                    payer_account: input,
                    ..valid
                },
            ),
            (
                CurField::UsageAccount,
                RawCurLine {
                    usage_account: input,
                    ..valid
                },
            ),
            (
                CurField::Region,
                RawCurLine {
                    region: input,
                    ..valid
                },
            ),
            (
                CurField::Service,
                RawCurLine {
                    service: input,
                    ..valid
                },
            ),
            (
                CurField::Usage,
                RawCurLine {
                    usage: input,
                    ..valid
                },
            ),
            (
                CurField::ResourceId,
                RawCurLine {
                    resource_id: Some(input),
                    ..valid
                },
            ),
            (
                CurField::Amount,
                RawCurLine {
                    amount: Some(input),
                    ..valid
                },
            ),
        ] {
            let error = if input.is_empty() {
                CurParseError::EmptyField(field)
            } else {
                CurParseError::FieldTooLong(field)
            };
            assert_eq!(parse_cur_line(&raw), Err(error));
        }
    }
    assert_eq!(
        parse_cur_line(&RawCurLine {
            period: "",
            ..valid
        }),
        Err(CurParseError::EmptyField(CurField::Period)),
    );
    for period in ["2026-1", "2026-00", "2026-13", "year-01", "0000-01"] {
        assert_eq!(
            parse_cur_line(&RawCurLine { period, ..valid }),
            Err(CurParseError::InvalidPeriod),
        );
    }
    let long_period = "0".repeat(MAX_IDENTITY_BYTES + 1);
    assert_eq!(
        parse_cur_line(&RawCurLine {
            period: &long_period,
            ..valid
        }),
        Err(CurParseError::InvalidPeriod),
    );

    let limit = "x".repeat(MAX_IDENTITY_BYTES);
    let amount = "0".repeat(MAX_AMOUNT_BYTES);
    let bounded = RawCurLine {
        usage: &limit,
        resource_id: Some(&limit),
        amount: Some(&amount),
        ..valid
    };
    assert_eq!(
        parse_cur_line(&bounded).map(|line| (
            line.usage(),
            line.resource_id(),
            line.amount().scaled_units()
        )),
        Ok((limit.as_str(), Some(limit.as_str()), 0))
    );
    let excessive = "0".repeat(MAX_AMOUNT_BYTES + 1);
    assert_eq!(
        parse_cur_line(&RawCurLine {
            amount: Some(&excessive),
            ..valid
        }),
        Err(CurParseError::FieldTooLong(CurField::Amount))
    );
    for currency in ["", "US", "USDD", "usd", "US1", "UÉ"] {
        assert_eq!(
            parse_cur_line(&RawCurLine { currency, ..valid }),
            Err(CurParseError::InvalidCurrency),
            "{currency:?}"
        );
    }
}
#[test]
fn malformed_billing_period_is_rejected_but_open_cur_identities_are_preserved() {
    let raw = RawCurLine {
        payer_account: "payer/acct:future",
        usage_account: "linked-account#2",
        region: "custom-region:partition-x",
        service: "NewService::v2",
        usage: "Unclassified Usage / Unit",
        period: "2026-13",
        currency: "USD",
        amount: Some("1.2300000000"),
        resource_id: Some("resource:opaque/value"),
    };
    assert_eq!(parse_cur_line(&raw), Err(CurParseError::InvalidPeriod));

    let accepted = RawCurLine {
        period: "2026-01",
        ..raw
    };
    let result = parse_cur_line(&accepted).map(|line| {
        (
            line.payer_account(),
            line.usage_account(),
            line.region(),
            line.service(),
            line.usage(),
            line.billing_period().year(),
            line.billing_period().month(),
            line.resource_id(),
        )
    });
    assert_eq!(
        result,
        Ok((
            "payer/acct:future",
            "linked-account#2",
            "custom-region:partition-x",
            "NewService::v2",
            "Unclassified Usage / Unit",
            2026,
            1,
            Some("resource:opaque/value"),
        ))
    );
}

fn cur_row<'a>(amount: Option<&'a str>, currency: &'a str) -> RawCurLine<'a> {
    RawCurLine {
        payer_account: "payer-0123",
        usage_account: "usage-4567",
        region: "eu-central-1",
        service: "AmazonEC2",
        usage: "BoxUsage:m5.large",
        period: "2026-03",
        currency,
        amount,
        resource_id: Some("i-0123"),
    }
}

fn consume_cur_pair<'a>(
    left: &RawCurLine<'a>,
    right: &RawCurLine<'a>,
) -> Result<(CurLine<'a>, CurLine<'a>, Money), CurParseError> {
    let left = parse_cur_line(left)?;
    let right = parse_cur_line(right)?;
    let total = add_money(left.amount(), right.amount()).map_err(CurParseError::InvalidAmount)?;
    Ok((left, right, total))
}

fn assert_cur_identity(line: CurLine<'_>) {
    assert_eq!(
        (
            line.payer_account(),
            line.usage_account(),
            line.region(),
            line.service(),
            line.usage(),
            line.period(),
            line.billing_period().year(),
            line.billing_period().month(),
            line.resource_id(),
        ),
        (
            "payer-0123",
            "usage-4567",
            "eu-central-1",
            "AmazonEC2",
            "BoxUsage:m5.large",
            "2026-03",
            2026,
            3,
            Some("i-0123"),
        ),
    );
}

#[test]
fn parsed_cur_rows_feed_exact_money_aggregation_and_ordered_errors() {
    for (currency, code) in [("USD", *b"USD"), ("EUR", *b"EUR")] {
        let left = cur_row(Some("0.1"), currency);
        let right = cur_row(Some("0.2"), currency);
        let accepted = consume_cur_pair(&left, &right).unwrap();
        assert_eq!(consume_cur_pair(&left, &right), Ok(accepted));
        assert_eq!(
            consume_cur_pair(&left, &cur_row(None, currency)),
            Err(CurParseError::MissingField(CurField::Amount)),
        );
        let (left, right, total) = accepted;
        assert_cur_identity(left);
        assert_cur_identity(right);
        assert_eq!(left.amount().scaled_units(), 1_000_000_000);
        assert_eq!(right.amount().scaled_units(), 2_000_000_000);
        assert_eq!(total.scaled_units(), 3_000_000_000);
        assert_eq!(total.currency().code(), code);
    }

    let credit_raw = cur_row(Some("-0.1"), "EUR");
    let credit = parse_cur_line(&credit_raw).unwrap();
    assert_cur_identity(credit);
    assert_eq!(credit.amount().scaled_units(), -1_000_000_000);
    assert_eq!(credit.amount().currency(), Currency::EUR);

    let maximum = cur_row(Some("17014118346046923173168730371.5884105727"), "USD");
    let tick = cur_row(Some("0.0000000001"), "USD");
    assert_eq!(
        parse_cur_line(&maximum).map(|line| line.amount().scaled_units()),
        Ok(i128::MAX),
    );
    let overflow = consume_cur_pair(&maximum, &tick).map(|(_, _, total)| total);
    assert_eq!(
        overflow,
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );

}

proptest! {
    #[test]
    fn accepted_cur_amount_has_exact_shared_decimal_value(
        negative in any::<bool>(),
        whole in 0_u32..=1_000_000,
        fraction in "[0-9]{1,10}",
    ) {
        let sign = if negative { "-" } else { "" };
        let text = format!("{sign}{whole}.{fraction}");
        let raw = RawCurLine {
            payer_account: "P",
            usage_account: "U",
            region: "us-east-1",
            service: "EC2",
            usage: "BoxUsage",
            period: "2026-01",
            currency: "USD",
            amount: Some(&text),
            resource_id: None,
        };
        let line = parse_cur_line(&raw);
        let digits = format!("{sign}{whole}{fraction:0<10}");
        let expected = digits.parse::<i128>().map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(line.map(|line| line.amount().scaled_units()), Ok(expected));
    }
}
