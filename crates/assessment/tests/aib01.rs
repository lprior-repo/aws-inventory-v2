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
    CurField, CurLine, CurParseError, MAX_AMOUNT_BYTES, MAX_IDENTITY_BYTES, RawCurLine,
    parse_cur_line, sum_cur_amounts,
};
use inventory_assessment::prices::p01::{
    Currency, Money, PriceDate, PriceError, PricedAmount, Rate, Unit, UsageQuantity, parse_decimal,
    price_quantity,
};
use proptest::prelude::*;

#[test]
fn valid_cur_line_preserves_required_fields_exact_amount_and_absent_resource() {
    let raw = RawCurLine {
        payer_account: "P",
        usage_account: Some("U"),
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
            Some("U"),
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
        usage_account: Some("U"),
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
        usage_account: Some("U"),
        region: "us-east-1",
        service: "EC2",
        usage: "BoxUsage",
        period: "2026-01",
        currency: "USD",
        amount: Some("not-money"),
        resource_id: Some("i-0123"),
    };
    for amount in [raw.amount, Some("  "), Some("\t"), Some("\u{2003}")] {
        assert_eq!(
            parse_cur_line(&RawCurLine { amount, ..raw }),
            Err(CurParseError::InvalidAmount(PriceError::InvalidDecimal)),
        );
    }
}

#[test]
fn overprecision_is_rejected_without_rounding() {
    let raw = RawCurLine {
        payer_account: "P",
        usage_account: Some("U"),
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
    for amount in ["0.1234567890x", "0.12345678901x", "-.12345678901"] {
        assert_eq!(
            parse_cur_line(&RawCurLine {
                amount: Some(amount),
                ..raw
            }),
            Err(CurParseError::InvalidAmount(PriceError::InvalidDecimal)),
            "{amount}"
        );
    }
}

#[test]
fn empty_and_oversized_fields_are_rejected_before_a_line_is_returned() {
    let valid = RawCurLine {
        payer_account: "P",
        usage_account: Some("U"),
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
                    usage_account: Some(input),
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
            if field == CurField::Region && input.is_empty() {
                let parsed = parse_cur_line(&raw)
                    .expect("missing region is retained for unknown allocation");
                assert_eq!(parsed.region(), "");
            } else {
                assert_eq!(parse_cur_line(&raw), Err(error));
            }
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
        usage_account: Some("linked-account#2"),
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
            Some("linked-account#2"),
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
        usage_account: Some("usage-4567"),
        region: "eu-central-1",
        service: "AmazonEC2",
        usage: "BoxUsage:m5.large",
        period: "2026-03",
        currency,
        amount,
        resource_id: Some("i-0123"),
    }
}

fn price_cur_line<'a>(raw: &RawCurLine<'a>) -> Result<(CurLine<'a>, PricedAmount), CurParseError> {
    let line = parse_cur_line(raw)?;
    let date = PriceDate::parse("2026-03-31")?;
    let quantity = UsageQuantity::new(Unit::Hours, parse_decimal("1.5")?)?;
    let rate = Rate::new(line.amount(), Unit::Hours, date);
    let priced = price_quantity(rate, quantity).map_err(CurParseError::InvalidAmount)?;
    Ok((line, priced))
}

#[test]
fn multibyte_identity_limits_are_bytes_and_precede_period_errors() {
    let mut id = "é".repeat(2048);
    let valid = cur_row(Some("1"), "USD");
    let raw = RawCurLine {
        payer_account: &id,
        resource_id: Some(&id),
        ..valid
    };
    assert_eq!(
        parse_cur_line(&raw).map(|line| (line.payer_account(), line.resource_id())),
        Ok((id.as_str(), Some(id.as_str()))),
    );
    id.push('x');
    for (field, current_raw) in [
        (
            CurField::PayerAccount,
            RawCurLine {
                payer_account: &id,
                period: "2026-00",
                ..valid
            },
        ),
        (
            CurField::ResourceId,
            RawCurLine {
                resource_id: Some(&id),
                ..valid
            },
        ),
    ] {
        assert_eq!(
            parse_cur_line(&current_raw),
            Err(CurParseError::FieldTooLong(field))
        );
    }
}

#[test]
fn blank_or_control_bearing_identities_reject_without_trimming_valid_names() {
    let valid = RawCurLine {
        service: " Données / 東京 ",
        ..cur_row(Some("0.1"), "USD")
    };
    let check = || {
        assert_eq!(
            parse_cur_line(&valid).map(|line| line.service()),
            Ok(valid.service)
        )
    };
    check();
    for (field, bad) in [
        (
            CurField::PayerAccount,
            RawCurLine {
                payer_account: " \t",
                ..valid
            },
        ),
        (
            CurField::UsageAccount,
            RawCurLine {
                usage_account: Some("\u{2003}"),
                ..valid
            },
        ),
        (
            CurField::Region,
            RawCurLine {
                region: "   ",
                ..valid
            },
        ),
        (
            CurField::Service,
            RawCurLine {
                service: "\0",
                ..valid
            },
        ),
        (
            CurField::Usage,
            RawCurLine {
                usage: "units\u{85}x",
                ..valid
            },
        ),
        (
            CurField::ResourceId,
            RawCurLine {
                resource_id: Some("i-2\n"),
                ..valid
            },
        ),
    ] {
        assert_eq!(
            parse_cur_line(&bad),
            Err(CurParseError::InvalidIdentity(field))
        );
        check();
    }
    for usage in [
        "                ",
        "                                \u{2003}",
        "               \u{7f}x",
        "0123456789abcdef\u{85}",
        "0123456789abcdef0123456789abcde\n",
    ] {
        assert_eq!(
            parse_cur_line(&RawCurLine { usage, ..valid }),
            Err(CurParseError::InvalidIdentity(CurField::Usage)),
        );
    }
    for usage in [
        "               é",
        "                字",
        "0123456789abcdef\u{2003}",
        "                               ~",
    ] {
        assert_eq!(
            parse_cur_line(&RawCurLine { usage, ..valid }).map(|line| line.usage()),
            Ok(usage)
        );
    }
    let oversized = "\0".repeat(MAX_IDENTITY_BYTES + 1);
    assert_eq!(
        parse_cur_line(&RawCurLine {
            usage: &oversized,
            ..valid
        }),
        Err(CurParseError::FieldTooLong(CurField::Usage))
    );
}

#[test]
fn credit_pairs_recover_after_negative_overflow_and_mixed_currencies() {
    let credit = cur_row(Some("-0.2"), "USD");
    let debit = cur_row(Some("0.1"), "USD");
    let rows = [credit, debit];
    let net = || sum_cur_amounts(&rows);
    let expected = Ok(Some(Money::new(-1_000_000_000, Currency::USD)));
    assert_eq!(net(), expected);
    let minimum = cur_row(Some("-17014118346046923173168730371.5884105728"), "USD");
    assert_eq!(
        parse_cur_line(&minimum).map(|line| line.amount().scaled_units()),
        Ok(i128::MIN)
    );
    assert_eq!(
        sum_cur_amounts(&[minimum, cur_row(Some("-0.0000000001"), "USD")]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(net(), expected);
    assert_eq!(
        sum_cur_amounts(&[credit, cur_row(Some("0.1"), "EUR")]),
        Err(CurParseError::InvalidAmount(PriceError::CurrencyMismatch)),
    );
    assert_eq!(net(), expected);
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
            Some("usage-4567"),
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
fn parsed_euro_credit_prices_exactly_and_missing_amount_does_not_retain_result()
-> Result<(), CurParseError> {
    let credit = cur_row(Some("-0.2"), "EUR");
    let accepted = price_cur_line(&credit);
    assert_eq!(accepted, price_cur_line(&credit));

    let (line, priced) = accepted?;
    assert_cur_identity(line);
    assert_eq!(line.amount().scaled_units(), -2_000_000_000);
    assert_eq!(line.amount().currency().code(), *b"EUR");
    assert_eq!(priced.amount(), Money::new(-3_000_000_000, Currency::EUR),);
    let rate_date = PriceDate::new(2026, 3, 31)?;
    assert_eq!(priced.rate_date(), rate_date);
    let (_, sterling) = price_cur_line(&cur_row(Some("-0.04"), "GBP"))?;
    assert_eq!(sterling.amount().scaled_units(), -600_000_000);
    assert_eq!(sterling.amount().currency().code(), *b"GBP");
    assert_eq!(sterling.rate_date(), rate_date);

    let missing = RawCurLine {
        amount: None,
        ..credit
    };
    assert_eq!(
        price_cur_line(&missing),
        Err(CurParseError::MissingField(CurField::Amount)),
    );
    assert_eq!(price_cur_line(&credit), Ok((line, priced)));
    Ok(())
}

#[test]
fn batch_preserves_dimensions_and_rejects_oversized_input_before_parsing() {
    let first = cur_row(Some("0.0000000001"), "USD");
    let mut batch = vec![first; 4096];
    let expected = Ok(Some(Money::new(4096, Currency::USD)));
    assert_eq!(sum_cur_amounts(&batch), expected);
    batch.insert(0, cur_row(None, "USD"));
    assert_eq!(sum_cur_amounts(&batch), Err(CurParseError::BatchTooLarge));
    batch.swap_remove(0);
    assert_eq!(sum_cur_amounts(&batch), expected);
    for (other, field) in [
        (
            RawCurLine {
                period: "2026-02",
                ..first
            },
            CurField::Period,
        ),
        (
            RawCurLine {
                region: "us-east-1",
                ..first
            },
            CurField::Region,
        ),
        (
            RawCurLine {
                service: "AmazonS3",
                ..first
            },
            CurField::Service,
        ),
        (
            RawCurLine {
                usage: "egress",
                ..first
            },
            CurField::Usage,
        ),
        (
            RawCurLine {
                usage_account: Some("other"),
                ..first
            },
            CurField::UsageAccount,
        ),
        (
            RawCurLine {
                payer_account: "other",
                ..first
            },
            CurField::PayerAccount,
        ),
        (
            RawCurLine {
                resource_id: None,
                ..first
            },
            CurField::ResourceId,
        ),
        (
            RawCurLine {
                resource_id: Some("i-0456"),
                ..first
            },
            CurField::ResourceId,
        ),
    ] {
        assert_eq!(
            sum_cur_amounts(&[first, other]),
            Err(CurParseError::DimensionMismatch(field))
        );
    }
}

#[test]
fn batch_addition_accepts_exact_signed_endpoints_and_rejects_adjacent_overflow() {
    let maximum = cur_row(Some("17014118346046923173168730371.5884105727"), "USD");
    let maximum_minus_tick = cur_row(Some("17014118346046923173168730371.5884105726"), "USD");
    let minimum = cur_row(Some("-17014118346046923173168730371.5884105728"), "USD");
    let minimum_plus_tick = cur_row(Some("-17014118346046923173168730371.5884105727"), "USD");
    let tick = cur_row(Some("0.0000000001"), "USD");
    let negative_tick = cur_row(Some("-0.0000000001"), "USD");

    assert_eq!(
        sum_cur_amounts(&[maximum_minus_tick, tick]),
        Ok(Some(Money::new(i128::MAX, Currency::USD))),
    );
    assert_eq!(
        sum_cur_amounts(&[minimum_plus_tick, negative_tick]),
        Ok(Some(Money::new(i128::MIN, Currency::USD))),
    );
    assert_eq!(
        sum_cur_amounts(&[maximum, tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(
        sum_cur_amounts(&[minimum, negative_tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(
        sum_cur_amounts(&[minimum, negative_tick, tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(
        sum_cur_amounts(&[maximum, tick, negative_tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(
        sum_cur_amounts(&[
            maximum,
            RawCurLine {
                currency: "EUR",
                ..tick
            }
        ]),
        Err(CurParseError::InvalidAmount(PriceError::CurrencyMismatch)),
    );
    assert_eq!(
        sum_cur_amounts(&[maximum_minus_tick, tick, tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    assert_eq!(
        sum_cur_amounts(&[minimum_plus_tick, negative_tick, negative_tick]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow)),
    );
    let missing = cur_row(None, "USD");
    for prefix in [
        [maximum_minus_tick, tick, tick],
        [minimum_plus_tick, negative_tick, negative_tick],
    ] {
        let [start, step, extra] = prefix;
        assert_eq!(
            sum_cur_amounts(&[start, step, extra, missing]),
            Err(CurParseError::InvalidAmount(PriceError::Overflow)),
        );
    }
    assert_eq!(
        sum_cur_amounts(&[maximum_minus_tick, tick]),
        Ok(Some(Money::new(i128::MAX, Currency::USD))),
    );
    assert_eq!(
        sum_cur_amounts(&[minimum_plus_tick, negative_tick]),
        Ok(Some(Money::new(i128::MIN, Currency::USD))),
    );
}

#[test]
fn batch_error_precedence_is_row_ordered_and_recovers() {
    let first = cur_row(Some("0.1"), "USD");
    let second = cur_row(Some("0.2"), "USD");
    let mismatched = RawCurLine {
        region: "us-west-2",
        currency: "EUR",
        ..second
    };
    assert_eq!(
        sum_cur_amounts(&[first, mismatched]),
        Err(CurParseError::DimensionMismatch(CurField::Region)),
    );
    let other_period_and_resource = RawCurLine {
        period: "2026-04",
        resource_id: Some("i-0456"),
        ..second
    };
    assert_eq!(
        sum_cur_amounts(&[first, other_period_and_resource]),
        Err(CurParseError::DimensionMismatch(CurField::Period)),
    );
    let overflowing_and_mismatched = RawCurLine {
        region: "us-west-2",
        ..cur_row(Some("17014118346046923173168730371.5884105727"), "USD")
    };
    assert_eq!(
        sum_cur_amounts(&[first, overflowing_and_mismatched]),
        Err(CurParseError::DimensionMismatch(CurField::Region)),
    );
    let missing_and_mismatched = RawCurLine {
        amount: None,
        ..mismatched
    };
    assert_eq!(
        sum_cur_amounts(&[first, missing_and_mismatched]),
        Err(CurParseError::MissingField(CurField::Amount)),
    );
    assert_eq!(
        sum_cur_amounts(&[first, second]),
        Ok(Some(Money::new(3_000_000_000, Currency::USD))),
    );
}

#[test]
fn parsed_cur_rows_feed_exact_money_aggregation_and_ordered_errors() -> Result<(), CurParseError> {
    assert_eq!(sum_cur_amounts(&[]), Ok(None));
    let unallocated = ["1.25", "-1.25"].map(|amount| RawCurLine {
        resource_id: None,
        ..cur_row(Some(amount), "USD")
    });
    assert_eq!(
        sum_cur_amounts(&unallocated),
        Ok(Some(Money::new(0, Currency::USD)))
    );
    let [debit, credit] = unallocated;
    let zero = Ok(Some(Money::new(0, Currency::USD)));
    assert_eq!(sum_cur_amounts(&unallocated), zero);
    assert_eq!(
        sum_cur_amounts(&[
            debit,
            credit,
            RawCurLine {
                amount: None,
                ..credit
            }
        ]),
        Err(CurParseError::MissingField(CurField::Amount))
    );
    assert_eq!(sum_cur_amounts(&unallocated), zero);
    let maximum = cur_row(Some("17014118346046923173168730371.5884105727"), "USD");
    let tick = cur_row(Some("0.0000000001"), "USD");
    let missing = cur_row(None, "USD");
    assert_eq!(
        sum_cur_amounts(&[maximum, tick, missing]),
        Err(CurParseError::InvalidAmount(PriceError::Overflow))
    );
    assert_eq!(
        sum_cur_amounts(&[missing, maximum, tick]),
        Err(CurParseError::MissingField(CurField::Amount))
    );
    assert_eq!(
        sum_cur_amounts(&[maximum]),
        Ok(Some(Money::new(i128::MAX, Currency::USD)))
    );
    for (currency, code) in [("USD", *b"USD"), ("EUR", *b"EUR"), ("GBP", *b"GBP")] {
        let left = cur_row(Some("0.1"), currency);
        let right = cur_row(Some("0.2"), currency);
        let rows = [left, right];
        let accepted = sum_cur_amounts(&rows);
        assert_eq!(sum_cur_amounts(&rows), accepted);
        assert_eq!(
            sum_cur_amounts(&[maximum, tick]),
            Err(CurParseError::InvalidAmount(PriceError::Overflow)),
        );
        assert_eq!(sum_cur_amounts(&rows), accepted);
        assert_eq!(
            sum_cur_amounts(&[left, right, cur_row(None, currency)]),
            Err(CurParseError::MissingField(CurField::Amount)),
        );
        assert_eq!(sum_cur_amounts(&rows), accepted);
        assert_eq!(
            sum_cur_amounts(&[left, right, cur_row(Some("0.12345678901x"), currency)]),
            Err(CurParseError::InvalidAmount(PriceError::InvalidDecimal))
        );
        assert_eq!(
            sum_cur_amounts(&[left, right, right])
                .map(|sum| sum.map(|money| (money.scaled_units(), money.currency().code()))),
            Ok(Some((5_000_000_000, code)))
        );
        let parsed_left = parse_cur_line(&left)?;
        let parsed_right = parse_cur_line(&right)?;
        assert_cur_identity(parsed_left);
        assert_cur_identity(parsed_right);
        assert_eq!(parsed_left.amount().scaled_units(), 1_000_000_000);
        assert_eq!(parsed_right.amount().scaled_units(), 2_000_000_000);
        let observed = |money: Money| (money.scaled_units(), money.currency().code());
        assert_eq!(
            accepted.map(|total| total.map(observed)),
            Ok(Some((3_000_000_000, code)))
        );
    }

    let credit_raw = cur_row(Some("-0.1"), "EUR");
    let parsed_credit = parse_cur_line(&credit_raw)?;
    assert_cur_identity(parsed_credit);
    assert_eq!(parsed_credit.amount().scaled_units(), -1_000_000_000);
    assert_eq!(parsed_credit.amount().currency(), Currency::EUR);
    Ok(())
}

#[test]
fn final_supported_december_retains_its_exact_period_and_amount() {
    let raw = RawCurLine {
        period: "9999-12",
        ..cur_row(Some("-1.25"), "EUR")
    };
    assert_eq!(
        parse_cur_line(&raw).map(|line| (
            line.billing_period().year(),
            line.billing_period().month(),
            line.amount(),
        )),
        Ok((9999, 12, Money::new(-12_500_000_000, Currency::EUR))),
    );
    assert_eq!(
        parse_cur_line(&RawCurLine {
            period: "9999-13",
            ..raw
        }),
        Err(CurParseError::InvalidPeriod),
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]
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
            usage_account: Some("U"),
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
        prop_assert_eq!(line.map(|item_line| item_line.amount().scaled_units()), Ok(expected));
    }

    #[test]
    fn public_batch_sum_matches_seeded_independent_integer_oracle(
        values in prop::collection::vec(-1_000_000_000_000_i64..=1_000_000_000_000_i64, 1..=32),
    ) {
        let amounts: Vec<String> = values
            .iter()
            .map(|value| {
                let signed = i128::from(*value);
                let magnitude = signed.abs();
                let sign = if signed < 0 { "-" } else { "" };
                format!(
                    "{sign}{}.{:010}",
                    magnitude / 10_000_000_000,
                    magnitude % 10_000_000_000,
                )
            })
            .collect();
        let rows: Vec<RawCurLine<'_>> = amounts
            .iter()
            .map(|amount| RawCurLine {
                amount: Some(amount),
                ..cur_row(None, "USD")
            })
            .collect();
        let expected: i128 = values.iter().map(|value| i128::from(*value)).sum();
        prop_assert_eq!(
            sum_cur_amounts(&rows),
            Ok(Some(Money::new(expected, Currency::USD))),
        );
    }
}
