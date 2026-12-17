use inventory_assessment::finance::charge_category::{ChargeCategory, classify_cur_line};
use inventory_assessment::finance::cur_line::{CurField, CurParseError};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, FieldState, MAX_CUR2_AMOUNT_BYTES,
    MAX_CUR2_IDENTITY_BYTES, MAX_CUR2_INTERVAL_BYTES, MAX_CUR2_ROWS, RequiredField, adapt_cur2_row,
    adapt_cur2_rows,
};
use inventory_assessment::finance::resource_identity::{
    CurResourceIdentity, UnmatchedReason, normalize_cur_line,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError};
use proptest::prelude::*;

fn row<'a>(
    row_number: usize,
    resource_id: Option<&'a str>,
    usage_amount: &'a str,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T12:30:00Z"),
        usage_end: Some("2026-01-05T13:30:00Z"),
        usage_amount: Some(usage_amount),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
    }
}

#[test]
fn valid_cur2_row_normalizes_cost_and_preserves_resource_usage_and_interval() {
    let input = row(7, Some("i-0123456789abcdef0"), "1.5", "0.1234567890");
    let normalized = adapt_cur2_row(&input).expect("valid CUR2 row");
    assert_eq!(normalized.row_number(), 7);
    assert_eq!(normalized.line_item_type(), "Usage");
    assert_eq!(normalized.usage_interval().start(), "2026-01-05T12:30:00Z");
    assert_eq!(normalized.usage_interval().end(), "2026-01-05T13:30:00Z");
    assert_eq!(normalized.usage_amount().scaled_units(), 15_000_000_000);
    assert_eq!(normalized.normalized().payer_account(), "123456789012");
    assert_eq!(normalized.normalized().usage_account(), "210987654321");
    assert_eq!(normalized.normalized().region(), "us-east-1");
    assert_eq!(normalized.normalized().service(), "AmazonEC2");
    assert_eq!(normalized.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(normalized.normalized().period(), "2026-01");
    assert_eq!(normalized.resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(normalized.amount().scaled_units(), 1_234_567_890);
    assert_eq!(normalized.currency(), Currency::USD);
}

#[test]
fn mixed_currency_rows_remain_ordered_and_cannot_be_combined() {
    let usd = row(18, Some("i-shared"), "1", "1.25");
    let eur = Cur2ExportRow {
        currency: Some("EUR"),
        ..row(17, Some("i-shared"), "1", "3.50")
    };

    let lines = adapt_cur2_rows(&[usd, eur]).expect("mixed-currency rows are independently valid");
    let [first, second]: &[_; 2] = lines.as_slice().try_into().expect("exactly two rows");
    assert_eq!(first.row_number(), 18);
    assert_eq!(first.resource_id(), Some("i-shared"));
    assert_eq!(first.currency(), Currency::USD);
    assert_eq!(first.amount().scaled_units(), 12_500_000_000);
    assert_eq!(second.row_number(), 17);
    assert_eq!(second.resource_id(), Some("i-shared"));
    assert_eq!(second.currency(), Currency::EUR);
    assert_eq!(second.amount().scaled_units(), 35_000_000_000);
    assert_eq!(
        first.amount().checked_add(second.amount()),
        Err(PriceError::CurrencyMismatch)
    );
}

#[test]
fn ordered_batch_survives_mixed_batch_rejection_and_replay() {
    let allocated = row(18, Some("i-0123456789abcdef0"), "2.25", "-0.125");
    let unallocated = Cur2ExportRow {
        line_item_type: Some("SavingsPlanNegation"),
        usage_amount: Some("-1"),
        amount: Some("-0.5"),
        resource_id: Some(""),
        ..row(17, None, "1", "1")
    };
    let inputs = [allocated, unallocated];
    let first = adapt_cur2_rows(&inputs).expect("valid ordered batch");
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].row_number(), 18);
    assert_eq!(first[0].resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(first[0].currency(), Currency::USD);
    assert_eq!(first[0].amount().scaled_units(), -1_250_000_000);
    assert_eq!(first[1].row_number(), 17);
    assert_eq!(first[1].line_item_type(), "SavingsPlanNegation");
    assert_eq!(first[1].normalized().service(), "AmazonEC2");
    assert_eq!(first[1].normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(first[1].normalized().period(), "2026-01");
    assert_eq!(first[1].resource_id(), None);
    assert_eq!(first[1].usage_amount().scaled_units(), -10_000_000_000);
    assert_eq!(first[1].amount().scaled_units(), -5_000_000_000);
    assert_eq!(first[1].currency(), Currency::USD);

    let invalid = Cur2ExportRow {
        amount: None,
        ..row(19, None, "1", "1")
    };
    let earlier_number_later_input = Cur2ExportRow {
        amount: None,
        ..row(4, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_rows(&[inputs[0], invalid, earlier_number_later_input, inputs[1]]),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 19,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Missing,
        })
    );
    assert_eq!(
        adapt_cur2_rows(&inputs).expect("replayed ordered batch"),
        first
    );
}

#[test]
fn invalid_required_amount_after_success_has_row_error_and_publishes_no_batch() {
    let accepted = row(3, Some("i-valid"), "1", "1.25");
    assert_eq!(
        adapt_cur2_row(&accepted).map(|line| line.amount().scaled_units()),
        Ok(12_500_000_000)
    );

    let invalid = Cur2ExportRow {
        amount: None,
        row_number: 4,
        ..row(4, Some("i-invalid"), "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&invalid),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 4,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Missing,
        })
    );
    assert_eq!(
        adapt_cur2_rows(&[accepted, invalid]),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 4,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Missing,
        })
    );
}

#[test]
fn malformed_payer_and_usage_accounts_are_rejected_after_success() -> Result<(), Cur2AdapterError> {
    let valid = Cur2ExportRow {
        payer_account: Some("001234567890"),
        usage_account: Some("009876543210"),
        ..row(70, Some("i-valid"), "1", "1.25")
    };
    let accepted = adapt_cur2_row(&valid)?;
    assert_eq!(accepted.normalized().payer_account(), "001234567890");
    assert_eq!(accepted.normalized().usage_account(), "009876543210");
    assert_eq!(accepted.amount(), Money::new(12_500_000_000, Currency::USD));

    let oversized = "1".repeat(MAX_CUR2_IDENTITY_BYTES);
    for account in [
        "",
        "12345678901",
        "1234567890123",
        "12345678901x",
        "12345678901 ",
        "+12345678901",
        "1234567890١",
        "12345678901١",
        oversized.as_str(),
    ] {
        let invalid_payer = Cur2ExportRow {
            row_number: 71,
            payer_account: Some(account),
            ..valid
        };
        let invalid_usage = Cur2ExportRow {
            row_number: 72,
            usage_account: Some(account),
            ..valid
        };
        for (invalid, field) in [
            (invalid_payer, CurField::PayerAccount),
            (invalid_usage, CurField::UsageAccount),
        ] {
            let row_number = invalid.row_number;
            let error = if account.is_empty() {
                Cur2AdapterError::Normalization {
                    row_number,
                    source: CurParseError::EmptyField(field),
                }
            } else {
                Cur2AdapterError::InvalidAccount { row_number, field }
            };
            assert_eq!(adapt_cur2_row(&invalid), Err(error), "{account:?}");
            assert_eq!(
                adapt_cur2_rows(&[valid, invalid]),
                Err(error),
                "{account:?}"
            );
        }
    }
    assert_eq!(adapt_cur2_row(&valid), Ok(accepted));
    Ok(())
}

#[test]
fn optional_resource_absence_keeps_normalized_line_and_usage() {
    let normalized = adapt_cur2_row(&row(5, None, "0", "0.00")).expect("row without resource");
    assert_eq!(normalized.resource_id(), None);
    assert_eq!(normalized.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(normalized.usage_amount().scaled_units(), 0);
}

#[test]
fn each_missing_required_cur2_field_has_its_row_and_field_error() {
    let valid = row(11, Some("i-1"), "1", "1");
    let cases = [
        (
            Cur2ExportRow {
                line_item_type: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType,
        ),
        (
            Cur2ExportRow {
                bill_billing_period_start_date: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate,
        ),
        (
            Cur2ExportRow {
                usage_start: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::UsageStart,
        ),
        (
            Cur2ExportRow {
                usage_end: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::UsageEnd,
        ),
        (
            Cur2ExportRow {
                usage_amount: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::UsageAmount,
        ),
        (
            Cur2ExportRow {
                amount: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
        ),
        (
            Cur2ExportRow {
                currency: None,
                ..valid
            },
            inventory_assessment::finance::cur2_adapter::RequiredField::Currency,
        ),
    ];
    for (invalid, field) in cases {
        assert_eq!(
            adapt_cur2_row(&invalid).err(),
            Some(Cur2AdapterError::InvalidRequiredField {
                row_number: 11,
                field,
                state: inventory_assessment::finance::cur2_adapter::FieldState::Missing,
            })
        );
    }
}

#[test]
fn empty_and_overlong_required_cur2_fields_are_not_published() {
    let valid = row(22, Some("i-1"), "1", "1");
    let empty_type = Cur2ExportRow {
        line_item_type: Some(""),
        ..valid
    };
    assert_eq!(
        adapt_cur2_row(&empty_type).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Empty,
        })
    );
    let too_long_type_text = "x".repeat(MAX_CUR2_IDENTITY_BYTES + 1);
    let too_long_type = Cur2ExportRow {
        line_item_type: Some(&too_long_type_text),
        ..valid
    };
    assert_eq!(
        adapt_cur2_row(&too_long_type).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType,
            state: inventory_assessment::finance::cur2_adapter::FieldState::TooLong,
        })
    );
    let too_long_start_text = "x".repeat(MAX_CUR2_INTERVAL_BYTES + 1);
    let too_long_start = Cur2ExportRow {
        usage_start: Some(&too_long_start_text),
        ..valid
    };
    assert_eq!(
        adapt_cur2_row(&too_long_start).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::UsageStart,
            state: inventory_assessment::finance::cur2_adapter::FieldState::TooLong,
        })
    );
    let too_long_amount_text = "1".repeat(MAX_CUR2_AMOUNT_BYTES + 1);
    let too_long_amount = Cur2ExportRow {
        amount: Some(&too_long_amount_text),
        ..valid
    };
    assert_eq!(
        adapt_cur2_row(&too_long_amount).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
            state: inventory_assessment::finance::cur2_adapter::FieldState::TooLong,
        })
    );
}

#[test]
fn currency_error_precedence_accounts_for_field_shape_and_input_order() {
    let malformed = Cur2ExportRow {
        currency: Some("US1"),
        ..row(23, None, "1", "1e3")
    };
    let malformed_currency = Cur2AdapterError::InvalidValue {
        row_number: 23,
        field: RequiredField::Currency,
    };
    assert_eq!(adapt_cur2_row(&malformed), Err(malformed_currency));
    assert_eq!(
        adapt_cur2_row(&Cur2ExportRow {
            amount: None,
            ..malformed
        }),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 23,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        })
    );

    let reversed = Cur2ExportRow {
        row_number: 6,
        usage_end: Some("2026-01-05T12:29:59Z"),
        ..malformed
    };
    assert_eq!(
        adapt_cur2_row(&reversed),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 6,
            field: RequiredField::UsageEnd,
        })
    );
    let overlong = Cur2ExportRow {
        currency: Some("USDD"),
        ..reversed
    };
    assert_eq!(
        adapt_cur2_row(&overlong),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 6,
            field: RequiredField::Currency,
            state: FieldState::TooLong,
        })
    );
    assert_eq!(
        adapt_cur2_rows(&[malformed, overlong]),
        Err(malformed_currency)
    );
}

#[test]
fn malformed_billing_period_start_date_is_rejected_with_row_context() {
    let input = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-02T00:00:00Z"),
        ..row(29, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&input),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 29,
            field:
                inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate,
        })
    );
}

#[test]
fn billing_period_fault_precedes_later_usage_interval_fault() {
    use inventory_assessment::finance::cur2_adapter::RequiredField;

    let input = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-30T00:00:00Z"),
        usage_start: Some("2026-01-05T13:30:00Z"),
        usage_end: Some("2026-01-05T12:30:00Z"),
        ..row(30, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&input),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 30,
            field: RequiredField::BillingPeriodStartDate,
        })
    );
}

#[test]
fn required_field_fault_precedes_semantic_billing_and_usage_faults() {
    use inventory_assessment::finance::cur2_adapter::{FieldState, RequiredField};

    let input = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-30T00:00:00Z"),
        usage_start: Some("2026-01-05T13:30:00Z"),
        usage_end: Some("2026-01-05T12:30:00Z"),
        amount: None,
        ..row(31, None, "1", "1")
    };
    let expected = Cur2AdapterError::InvalidRequiredField {
        row_number: 31,
        field: RequiredField::Amount,
        state: FieldState::Missing,
    };
    assert_eq!(adapt_cur2_row(&input), Err(expected));

    let valid = row(33, None, "1", "1");
    let reversed_with_missing_amount = Cur2ExportRow {
        bill_billing_period_start_date: valid.bill_billing_period_start_date,
        ..input
    };
    assert_eq!(
        adapt_cur2_rows(&[valid, reversed_with_missing_amount]),
        Err(expected)
    );
}

#[test]
fn earliest_structural_required_fault_wins_before_later_missing_fields() {
    use inventory_assessment::finance::cur2_adapter::{FieldState, RequiredField};

    let input = Cur2ExportRow {
        bill_billing_period_start_date: None,
        usage_start: Some("2026-01-05T13:30:00Z"),
        usage_end: Some("2026-01-05T12:30:00Z"),
        amount: None,
        ..row(32, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&input),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 32,
            field: RequiredField::BillingPeriodStartDate,
            state: FieldState::Missing,
        })
    );
}

#[test]
fn billing_month_comes_from_the_export_billing_period_not_usage_start() {
    let input = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T23:00:00Z"),
        usage_end: Some("2026-02-01T00:00:00Z"),
        ..row(30, Some("i-month-boundary"), "1", "0.25")
    };
    let normalized = adapt_cur2_row(&input).expect("valid billing and usage periods");
    assert_eq!(normalized.normalized().period(), "2026-02");
    assert_eq!(normalized.usage_interval().start(), "2026-01-31T23:00:00Z");
    assert_eq!(normalized.usage_interval().end(), "2026-02-01T00:00:00Z");
}

#[test]
fn fractional_timestamp_ordering_distinguishes_nine_tenths_from_nine_hundredths() {
    use inventory_assessment::finance::cur2_adapter::RequiredField;

    let reversed = Cur2ExportRow {
        usage_start: Some("2026-01-05T12:30:00.9Z"),
        usage_end: Some("2026-01-05T12:30:00.10Z"),
        ..row(39, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&reversed),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 39,
            field: RequiredField::UsageEnd,
        })
    );

    let ordered = Cur2ExportRow {
        usage_start: Some("2026-01-05T12:30:00.09Z"),
        usage_end: Some("2026-01-05T12:30:00.10Z"),
        ..row(40, None, "1", "1")
    };
    let normalized = adapt_cur2_row(&ordered).expect("fractional interval is ordered");
    assert_eq!(
        normalized.usage_interval().start(),
        "2026-01-05T12:30:00.09Z"
    );
    assert_eq!(normalized.usage_interval().end(), "2026-01-05T12:30:00.10Z");
}

#[test]
fn cross_month_mixed_currency_batch_replays() -> Result<(), Box<dyn std::error::Error>> {
    let usd = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T23:59:59.012345678Z"),
        usage_end: Some("2026-02-01T00:00:00.123456789Z"),
        ..row(
            90,
            Some("i-0123456789abcdef0"),
            "1.0000000001",
            "0.1234567891",
        )
    };
    let eur = Cur2ExportRow {
        line_item_type: Some("SavingsPlanNegation"),
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T20:00:00Z"),
        usage_end: Some("2026-01-31T21:00:00Z"),
        currency: Some("EUR"),
        ..row(12, None, "-2.0000000001", "-0.9876543219")
    };
    let rows = [usd, eur];
    let accepted = adapt_cur2_rows(&rows)?;
    assert_cross_month_consumers(accepted.as_slice().try_into()?);

    let invalid = Cur2ExportRow {
        row_number: 2,
        amount: Some("not-a-decimal"),
        ..eur
    };
    let rejection = Cur2AdapterError::Normalization {
        row_number: 2,
        source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
    };
    assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
    assert_eq!(adapt_cur2_rows(&[usd, invalid, eur]), Err(rejection));

    let replay = adapt_cur2_rows(&rows)?;
    assert_eq!(replay, accepted);
    assert_cross_month_consumers(replay.as_slice().try_into()?);
    Ok(())
}

fn assert_cross_month_consumers([usd, eur]: &[Cur2Line<'_>; 2]) {
    let usd = classify_cur_line(usd);
    let eur = classify_cur_line(eur);
    assert_eq!(usd.category(), ChargeCategory::Usage);
    assert_eq!(eur.category(), ChargeCategory::Discount);
    let (usd, eur) = (usd.line(), eur.line());
    assert_eq!(usd.row_number(), 90);
    assert_eq!(eur.row_number(), 12);
    assert_eq!(usd.line_item_type(), "Usage");
    assert_eq!(eur.line_item_type(), "SavingsPlanNegation");
    assert_eq!(usd.normalized().period(), "2026-02");
    assert_eq!(eur.normalized().period(), "2026-02");
    assert_eq!(
        usd.usage_interval().start(),
        "2026-01-31T23:59:59.012345678Z"
    );
    assert_eq!(usd.usage_interval().end(), "2026-02-01T00:00:00.123456789Z");
    assert_eq!(eur.usage_interval().start(), "2026-01-31T20:00:00Z");
    assert_eq!(eur.usage_interval().end(), "2026-01-31T21:00:00Z");
    assert_eq!(usd.usage_amount().scaled_units(), 10_000_000_001);
    assert_eq!(eur.usage_amount().scaled_units(), -20_000_000_001);
    assert_eq!(usd.amount(), Money::new(1_234_567_891, Currency::USD));
    assert_eq!(eur.amount(), Money::new(-9_876_543_219, Currency::EUR));
    assert_eq!(usd.resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(eur.resource_id(), None);
    assert!(matches!(
        normalize_cur_line(usd.normalized()),
        CurResourceIdentity::Matched(key)
            if key.resource_id().as_str() == "i-0123456789abcdef0"
                && key.account().as_str() == "210987654321"
                && key.region().as_str() == "us-east-1"
                && key.service().as_str() == "ec2"
    ));
    assert_eq!(
        normalize_cur_line(eur.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
}

#[test]
fn reservation_evidence_must_match_row_service() -> Result<(), Cur2AdapterError> {
    let rds_fee = Cur2ExportRow {
        line_item_type: Some("Fee"),
        service: Some("AmazonRDS"),
        usage: Some("HeavyUsage:db.r6g.large"),
        reservation_arn: Some("arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance"),
        ..row(91, None, "0", "1")
    };
    let true_up = Cur2ExportRow {
        line_item_type: Some("Fee"),
        region: Some("eu-west-1"),
        usage_account: Some("012345678901"),
        usage: Some("EU-HeavyUsage:m5.large"),
        reservation_arn: Some(
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/\
             riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
        ),
        ..row(92, None, "0", "42.50")
    };
    let fees = [rds_fee, true_up];
    let lines = adapt_cur2_rows(&fees)?;
    assert_eq!(lines.len(), fees.len());
    for (line, fee) in lines.iter().zip(&fees) {
        let charge = classify_cur_line(line);
        assert_eq!(
            (charge.line().reservation_arn(), charge.category()),
            (fee.reservation_arn, ChargeCategory::Commitment)
        );
    }
    for invalid in [
        Cur2ExportRow {
            row_number: 5,
            service: Some("AmazonEC2"),
            ..rds_fee
        },
        Cur2ExportRow {
            row_number: 6,
            reservation_arn: Some(
                "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/\
                 f8c204c1-5d71-4215-886f-17a3f64ea972",
            ),
            ..true_up
        },
        Cur2ExportRow {
            row_number: 8,
            service: Some("AmazonDynamoDB"),
            usage: Some("ReadCapacityUnit-Hrs"),
            reservation_arn: Some("arn:aws:dynamodb:us-east-1:123456789012:table/orders"),
            ..rds_fee
        },
    ] {
        let row_number = invalid.row_number;
        let rejection = Cur2AdapterError::InvalidReservation { row_number };
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[rds_fee, invalid]), Err(rejection));
    }
    Ok(())
}

#[test]
fn malformed_impossible_and_reversed_usage_intervals_are_row_specific() {
    use inventory_assessment::finance::cur2_adapter::RequiredField;

    for (input, field) in [
        (
            Cur2ExportRow {
                usage_start: Some("2026-01junk"),
                ..row(33, None, "1", "1")
            },
            RequiredField::UsageStart,
        ),
        (
            Cur2ExportRow {
                usage_end: Some("x"),
                ..row(34, None, "1", "1")
            },
            RequiredField::UsageEnd,
        ),
        (
            Cur2ExportRow {
                usage_start: Some("2026-02-30T00:00:00Z"),
                ..row(35, None, "1", "1")
            },
            RequiredField::UsageStart,
        ),
        (
            Cur2ExportRow {
                usage_start: Some("2026-01-05T13:30:00Z"),
                usage_end: Some("2026-01-05T12:30:00Z"),
                ..row(36, None, "1", "1")
            },
            RequiredField::UsageEnd,
        ),
        (
            Cur2ExportRow {
                usage_start: Some("2026-01-05T12:30:00.000000002Z"),
                usage_end: Some("2026-01-05T12:30:00.000000001Z"),
                ..row(37, None, "1", "1")
            },
            RequiredField::UsageEnd,
        ),
    ] {
        assert_eq!(
            adapt_cur2_row(&input),
            Err(Cur2AdapterError::InvalidValue {
                row_number: input.row_number,
                field,
            })
        );
    }
}

#[test]
fn negative_usage_amount_is_preserved_for_signed_adjustment_rows() {
    let input = Cur2ExportRow {
        line_item_type: Some("SavingsPlanNegation"),
        usage_amount: Some("-1.25"),
        amount: Some("-0.5"),
        ..row(38, None, "1", "1")
    };
    let normalized = adapt_cur2_row(&input).expect("signed adjustment values are valid");
    assert_eq!(normalized.normalized().payer_account(), "123456789012");
    assert_eq!(normalized.normalized().usage_account(), "210987654321");
    assert_eq!(normalized.resource_id(), None);
    assert_eq!(normalized.usage_amount().scaled_units(), -12_500_000_000);
    assert_eq!(normalized.amount().scaled_units(), -5_000_000_000);
}

#[test]
fn underlying_required_identity_and_period_errors_keep_the_cur_row_number() {
    let no_region = Cur2ExportRow {
        region: None,
        ..row(31, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&no_region).err(),
        Some(Cur2AdapterError::Normalization {
            row_number: 31,
            source: CurParseError::EmptyField(CurField::Region),
        })
    );
    let malformed_period = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-13-01T00:00:00Z"),
        ..row(32, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&malformed_period),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 32,
            field:
                inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate,
        })
    );
}

#[test]
fn malformed_amount_usage_and_interval_are_rejected_with_row_context() {
    let invalid_cost = Cur2ExportRow {
        amount: Some("1e3"),
        ..row(41, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&invalid_cost).err(),
        Some(Cur2AdapterError::Normalization {
            row_number: 41,
            source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
        })
    );
    let invalid_usage = Cur2ExportRow {
        usage_amount: Some("not-a-number"),
        ..row(42, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&invalid_usage),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 42,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::UsageAmount,
        })
    );
    let missing_interval = Cur2ExportRow {
        usage_end: Some(""),
        ..row(43, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&missing_interval).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 43,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::UsageEnd,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Empty,
        })
    );
}

#[test]
fn equal_instants_reject_usage_but_not_instantaneous_fees() {
    let mut input = row(77, None, "1", "0.01");
    input.usage_end = Some("2026-01-05T12:30:00.000Z");
    let rejection = Err(Cur2AdapterError::InvalidValue {
        row_number: 77,
        field: RequiredField::UsageEnd,
    });
    for kind in ["Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"] {
        input.line_item_type = Some(kind);
        assert_eq!(adapt_cur2_row(&input), rejection, "{kind}");
    }
    input.line_item_type = Some("Fee");
    assert_eq!(
        adapt_cur2_row(&input).map(|line| line.amount().scaled_units()),
        Ok(100_000_000)
    );
    let missing = Cur2ExportRow {
        line_item_type: Some("Usage"),
        amount: None,
        ..input
    };
    assert_eq!(
        adapt_cur2_rows(&[input, missing]),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 77,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        })
    );
}

#[test]
fn extra_decimal_places_are_accepted_only_when_exact() {
    let valid = row(78, None, "-1.23000000000", "0.0000000001000");
    let line = adapt_cur2_row(&valid).expect("lossless trailing zeros");
    assert_eq!(line.usage_amount().scaled_units(), -12_300_000_000);
    assert_eq!(line.amount().scaled_units(), 1);
    let invalid = Cur2ExportRow {
        amount: Some("0.00000000011"),
        ..valid
    };
    assert_eq!(
        adapt_cur2_row(&invalid),
        Err(Cur2AdapterError::Normalization {
            row_number: 78,
            source: CurParseError::InvalidAmount(PriceError::TooPrecise),
        })
    );
}

#[test]
fn signed_scaled_amount_overflow_is_rejected_next_to_the_valid_scale_ten_boundary() {
    for (row_number, amount) in [
        (79, "20000000000000000000000000000.5"),
        (81, "17014118346046923173168730371.5884105728"),
    ] {
        assert_eq!(
            adapt_cur2_row(&row(row_number, None, "1", amount)),
            Err(Cur2AdapterError::Normalization {
                row_number,
                source: CurParseError::InvalidAmount(PriceError::Overflow),
            })
        );
    }

    let signed_maximum = row(80, None, "1", "17014118346046923173168730371.5884105727");
    let normalized = adapt_cur2_row(&signed_maximum).expect("i128::MAX is exactly representable");
    assert_eq!(normalized.amount().scaled_units(), i128::MAX);
}

#[test]
fn exact_field_byte_limits_are_accepted() {
    let max_identity = "x".repeat(MAX_CUR2_IDENTITY_BYTES);
    let max_interval = format!(
        "2026-01-05T12:30:00.{}Z",
        "0".repeat(MAX_CUR2_INTERVAL_BYTES - 21)
    );
    let max_amount = "0".repeat(MAX_CUR2_AMOUNT_BYTES);
    let input = Cur2ExportRow {
        line_item_type: Some(&max_identity),
        region: Some(&max_identity),
        service: Some(&max_identity),
        usage: Some(&max_identity),
        usage_start: Some(&max_interval),
        usage_end: Some(&max_interval),
        usage_amount: Some(&max_amount),
        amount: Some(&max_amount),
        ..row(51, Some(&max_identity), "0", "0")
    };
    let normalized = adapt_cur2_row(&input).expect("each exact byte limit is accepted");
    assert_eq!(normalized.normalized().payer_account(), "123456789012");
    assert_eq!(normalized.normalized().usage_account(), "210987654321");
    assert_eq!(normalized.line_item_type(), max_identity);
    assert_eq!(normalized.normalized().region(), max_identity);
    assert_eq!(normalized.normalized().service(), max_identity);
    assert_eq!(normalized.normalized().usage(), max_identity);
    assert_eq!(normalized.resource_id(), Some(max_identity.as_str()));
    assert_eq!(normalized.usage_interval().start(), max_interval);
    assert_eq!(normalized.usage_interval().end(), max_interval);
    assert_eq!(normalized.usage_amount().scaled_units(), 0);
    assert_eq!(normalized.amount().scaled_units(), 0);
}

#[test]
fn exact_row_count_limit_is_accepted_and_one_above_is_rejected() {
    let template = row(1, None, "1", "1");
    let exact = vec![template; MAX_CUR2_ROWS];
    let normalized = adapt_cur2_rows(&exact).expect("exact configured limit accepted");
    assert_eq!(normalized.len(), MAX_CUR2_ROWS);
    let above = vec![template; MAX_CUR2_ROWS + 1];
    assert_eq!(adapt_cur2_rows(&above), Err(Cur2AdapterError::TooManyRows));
}

fn decimal() -> impl Strategy<Value = String> {
    (any::<i64>(), 0_u8..=10, 0_u64..10_000_000_000).prop_map(|(whole, scale, fraction)| {
        if scale == 0 {
            whole.to_string()
        } else {
            let digits = usize::from(scale);
            let fraction = fraction.rem_euclid(10_u64.pow(u32::from(scale)));
            format!("{whole}.{fraction:0digits$}")
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    #[test]
    fn accepted_cur2_decimal_preserves_usage_and_cost_through_public_api(
        usage in decimal(),
        cost in decimal(),
        resource in prop::option::of("i-[a-f0-9]{1,17}"),
    ) {
        let input = row(63, resource.as_deref(), &usage, &cost);
        let normalized = adapt_cur2_row(&input);
        let expected_scaled = |value: &str| {
            let (negative, unsigned) = value
                .strip_prefix('-')
                .map_or((false, value), |digits| (true, digits));
            let (whole, fractional) = unsigned.split_once('.').unwrap_or((unsigned, ""));
            let fractional_digits = fractional.len();
            let whole: i128 = whole.parse().expect("generated whole number");
            let fractional: i128 = if fractional.is_empty() {
                0
            } else {
                fractional.parse().expect("generated fractional digits")
            };
            let fraction_scale = 10_i128.pow(
                u32::try_from(fractional_digits).expect("bounded generated scale"),
            );
            let scaled = whole * 10_000_000_000 + fractional * (10_000_000_000 / fraction_scale);
            if negative {
                -scaled
            } else {
                scaled
            }
        };
        let usage_expected = expected_scaled(&usage);
        let cost_expected = expected_scaled(&cost);
        prop_assert_eq!(normalized.as_ref().map(|line| line.usage_amount().scaled_units()), Ok(usage_expected));
        prop_assert_eq!(normalized.as_ref().map(|line| line.amount().scaled_units()), Ok(cost_expected));
        prop_assert_eq!(normalized.as_ref().map(|line| line.resource_id()), Ok(resource.as_deref()));
        prop_assert_eq!(adapt_cur2_row(&input), normalized);
    }

    #[test]
    fn a_nonzero_eleventh_fractional_digit_is_rejected(
        whole in any::<i64>(),
        fraction in 0_u64..10_000_000_000,
    ) {
        let mut value = format!("{whole}.{fraction:010}");
        prop_assert!(adapt_cur2_row(&row(64, None, &value, &value)).is_ok());
        value.push('1');
        prop_assert_eq!(
            adapt_cur2_row(&row(65, None, &value, "0")),
            Err(Cur2AdapterError::InvalidValue {
                row_number: 65,
                field: RequiredField::UsageAmount,
            })
        );
        prop_assert_eq!(
            adapt_cur2_row(&row(66, None, "0", &value)),
            Err(Cur2AdapterError::Normalization {
                row_number: 66,
                source: CurParseError::InvalidAmount(PriceError::TooPrecise),
            })
        );
    }
}
