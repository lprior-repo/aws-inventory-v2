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

#[path = "aib04/arn_resource.rs"]
mod arn_resource;
#[path = "aib04/consumers.rs"]
mod consumers;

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
        bedrock_model: None,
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
    assert_eq!(
        normalized.normalized().usage_account(),
        Some("210987654321")
    );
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
    assert_eq!(accepted.normalized().usage_account(), Some("009876543210"));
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
    let baseline = row(5, None, "0", "0.00");
    let normalized = adapt_cur2_row(&baseline).expect("row without resource");
    assert_eq!(normalized.resource_id(), None);
    assert_eq!(normalized.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(normalized.usage_amount().scaled_units(), 0);
    assert_eq!(
        normalize_cur_line(normalized.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
    for resource_id in [Some(""), Some("   "), Some(" \u{00a0}\u{2003}")] {
        let input = Cur2ExportRow {
            resource_id,
            ..baseline
        };
        assert_eq!(adapt_cur2_row(&input), Ok(normalized));
    }
}

#[test]
fn controls_in_resource_evidence_are_not_absence() {
    let accepted = row(5, Some("i-valid"), "1", "1");
    let before = adapt_cur2_row(&accepted).expect("valid resource");
    assert_eq!(before.resource_id(), Some("i-valid"));
    let rejection = Cur2AdapterError::Normalization {
        row_number: 6,
        source: CurParseError::InvalidIdentity(CurField::ResourceId),
    };
    for resource in [
        "\t",
        " \t",
        "\u{0085}",
        "i-valid\n",
        "i-valid\u{009f}",
        "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:\t",
        "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb\u{000b}Example",
    ] {
        let invalid = row(6, Some(resource), "1", "1");
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[accepted, invalid]), Err(rejection));
        assert_eq!(adapt_cur2_row(&accepted), Ok(before));
    }
    for control in ('\0'..='\u{1f}').chain('\u{7f}'..='\u{9f}') {
        let resource = format!(
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb{control}Example"
        );
        let invalid = row(6, Some(&resource), "1", "1");
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection), "{control:?}");
        assert_eq!(adapt_cur2_rows(&[accepted, invalid]), Err(rejection));
        assert_eq!(adapt_cur2_row(&accepted), Ok(before));
    }
    let invalid_kind = Cur2ExportRow {
        line_item_type: Some("   "),
        ..row(6, Some(" \t"), "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&invalid_kind),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 6,
            field: RequiredField::LineItemType,
        })
    );
    let oversized_blank = " ".repeat(MAX_CUR2_IDENTITY_BYTES + 1);
    assert_eq!(
        adapt_cur2_row(&row(6, Some(&oversized_blank), "1", "1")),
        Err(Cur2AdapterError::Normalization {
            row_number: 6,
            source: CurParseError::FieldTooLong(CurField::ResourceId),
        })
    );
    assert_eq!(adapt_cur2_row(&accepted), Ok(before));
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
fn blank_or_control_line_item_types_are_invalid_values_and_unknown_types_stay_visible() {
    let valid = row(23, Some("i-valid"), "1", "1");
    assert!(adapt_cur2_row(&valid).is_ok());
    for (row_number, line_item_type) in [
        (24, " \t"),
        (25, "\u{00a0}"),
        (26, "Usage\n"),
        (27, "Usage\0"),
    ] {
        let invalid = Cur2ExportRow {
            row_number,
            line_item_type: Some(line_item_type),
            ..valid
        };
        let rejection = Cur2AdapterError::InvalidValue {
            row_number,
            field: RequiredField::LineItemType,
        };
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[valid, invalid]), Err(rejection));
    }

    let unknown = Cur2ExportRow {
        row_number: 28,
        line_item_type: Some(" CustomAdjustment "),
        ..valid
    };
    let line = adapt_cur2_row(&unknown).expect("nonblank unknown line type is preserved");
    let charge = classify_cur_line(&line);
    assert_eq!(charge.line().line_item_type(), " CustomAdjustment ");
    assert_eq!(charge.category(), ChargeCategory::Unclassified);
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
fn mixed_fault_batch_replays_the_exact_first_error_in_each_input_order() {
    let accepted = row(20, Some("i-valid"), "1", "1");
    let published = adapt_cur2_rows(&[accepted]).expect("valid prefix succeeds on its own");
    let bad_currency = Cur2ExportRow {
        currency: Some("US1"),
        ..row(23, None, "1", "1e3")
    };
    let bad_payer = Cur2ExportRow {
        payer_account: Some("123"),
        ..row(6, None, "1", "1e3")
    };
    for (rows, rejection) in [
        (
            [accepted, bad_currency, bad_payer],
            Cur2AdapterError::InvalidValue {
                row_number: 23,
                field: RequiredField::Currency,
            },
        ),
        (
            [accepted, bad_payer, bad_currency],
            Cur2AdapterError::Normalization {
                row_number: 6,
                source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
            },
        ),
    ] {
        assert_eq!(adapt_cur2_rows(&rows), Err(rejection));
        assert_eq!(adapt_cur2_rows(&rows), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[accepted]).as_ref(), Ok(&published));
    }
}

#[test]
fn leap_and_non_leap_centuries_validate_february_29_usage_and_replay_after_rejection() {
    use inventory_assessment::finance::cur2_adapter::RequiredField;

    let leap_century = Cur2ExportRow {
        bill_billing_period_start_date: Some("2000-02-01T00:00:00Z"),
        usage_start: Some("2000-02-28T23:00:00Z"),
        usage_end: Some("2000-02-29T00:00:00Z"),
        ..row(90, Some("i-leap-century"), "1", "1")
    };
    let normalized = adapt_cur2_row(&leap_century).expect("2000 is a leap year");
    assert_eq!(normalized.row_number(), 90);
    assert_eq!(normalized.normalized().period(), "2000-02");
    assert_eq!(normalized.usage_interval().end(), "2000-02-29T00:00:00Z");

    let non_leap_century = Cur2ExportRow {
        bill_billing_period_start_date: Some("1900-02-01T00:00:00Z"),
        usage_start: Some("1900-02-28T23:00:00Z"),
        usage_end: Some("1900-02-29T00:00:00Z"),
        ..row(91, Some("i-non-leap-century"), "1", "1")
    };
    let expected = Cur2AdapterError::InvalidValue {
        row_number: 91,
        field: RequiredField::UsageEnd,
    };
    assert_eq!(adapt_cur2_row(&non_leap_century), Err(expected));
    assert_eq!(
        adapt_cur2_rows(&[leap_century, non_leap_century]),
        Err(expected)
    );

    let replayed = adapt_cur2_rows(&[leap_century]).expect("fresh replay succeeds after rejection");
    assert_eq!(replayed.len(), 1);
    assert_eq!(replayed[0].row_number(), 90);
    assert_eq!(replayed[0].normalized().period(), "2000-02");
    assert_eq!(replayed[0].usage_interval().end(), "2000-02-29T00:00:00Z");
}

fn assert_leap_day_consumer_result(line: &Cur2Line<'_>) {
    assert_eq!(line.row_number(), 92);
    assert_eq!(line.line_item_type(), "Usage");
    assert_eq!(line.reservation_arn(), None);
    assert_eq!(line.normalized().payer_account(), "123456789012");
    assert_eq!(line.normalized().usage_account(), Some("210987654321"));
    assert_eq!(line.normalized().region(), "us-east-1");
    assert_eq!(line.normalized().service(), "AmazonEC2");
    assert_eq!(line.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(line.normalized().period(), "2004-02");
    assert_eq!(line.usage_interval().start(), "2004-02-29T23:00:00Z");
    assert_eq!(line.usage_interval().end(), "2004-03-01T00:00:00Z");
    assert_eq!(line.usage_amount().scaled_units(), 15_000_000_000);
    assert_eq!(line.amount().scaled_units(), 1_250_000_000);
    assert_eq!(line.currency(), Currency::USD);
    assert_eq!(line.resource_id(), Some("i-leap-day"));

    let charge = classify_cur_line(line);
    assert_eq!(charge.category(), ChargeCategory::Usage);
    let identity = normalize_cur_line(charge.line().normalized());
    assert!(matches!(
        identity,
        CurResourceIdentity::Matched(key)
            if key.resource_id().as_str() == "i-leap-day"
                && key.account().as_str() == "210987654321"
                && key.region().as_str() == "us-east-1"
                && key.service().as_str() == "ec2"
    ));
}

#[test]
fn leap_day_usage_through_march_first_replays_through_single_and_batch_consumers() {
    let leap_day = Cur2ExportRow {
        bill_billing_period_start_date: Some("2004-02-01T00:00:00Z"),
        usage_start: Some("2004-02-29T23:00:00Z"),
        usage_end: Some("2004-03-01T00:00:00Z"),
        ..row(92, Some("i-leap-day"), "1.5", "0.125")
    };
    let non_leap_day = Cur2ExportRow {
        row_number: 93,
        bill_billing_period_start_date: Some("1900-02-01T00:00:00Z"),
        usage_start: Some("1900-02-29T23:00:00Z"),
        usage_end: Some("1900-03-01T00:00:00Z"),
        ..leap_day
    };
    let rejection = Cur2AdapterError::InvalidValue {
        row_number: 93,
        field: RequiredField::UsageStart,
    };

    let single = adapt_cur2_row(&leap_day).expect("leap-day usage is valid");
    assert_leap_day_consumer_result(&single);
    assert_eq!(adapt_cur2_row(&non_leap_day), Err(rejection));
    let single_replay = adapt_cur2_row(&leap_day).expect("single-row replay succeeds");
    assert_leap_day_consumer_result(&single_replay);

    let unallocated_tail = Cur2ExportRow {
        row_number: 94,
        line_item_type: Some("SavingsPlanNegation"),
        bill_billing_period_start_date: Some("2004-02-01T00:00:00Z"),
        usage_start: Some("2004-03-01T00:00:00Z"),
        usage_end: Some("2004-03-01T01:00:00Z"),
        usage_amount: Some("-2.5"),
        amount: Some("-0.125"),
        resource_id: Some(""),
        ..leap_day
    };
    let valid_batch = [leap_day, unallocated_tail];
    let batch = adapt_cur2_rows(&valid_batch).expect("leap-day batch is valid");
    assert_leap_day_batch(&batch);
    assert_eq!(
        adapt_cur2_rows(&[leap_day, non_leap_day, unallocated_tail]),
        Err(rejection)
    );
    let batch_replay = adapt_cur2_rows(&valid_batch).expect("batch replay succeeds");
    assert_leap_day_batch(&batch_replay);
}

fn assert_leap_day_batch(lines: &[Cur2Line<'_>]) {
    let [leap_day, unallocated_tail]: &[_; 2] =
        lines.try_into().expect("two ordered leap-day batch rows");
    assert_leap_day_consumer_result(leap_day);
    assert_eq!(unallocated_tail.row_number(), 94);
    assert_eq!(unallocated_tail.line_item_type(), "SavingsPlanNegation");
    assert_eq!(unallocated_tail.reservation_arn(), None);
    assert_eq!(
        unallocated_tail.normalized().payer_account(),
        "123456789012"
    );
    assert_eq!(
        unallocated_tail.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(unallocated_tail.normalized().region(), "us-east-1");
    assert_eq!(unallocated_tail.normalized().service(), "AmazonEC2");
    assert_eq!(unallocated_tail.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(unallocated_tail.normalized().period(), "2004-02");
    assert_eq!(
        unallocated_tail.usage_interval().start(),
        "2004-03-01T00:00:00Z"
    );
    assert_eq!(
        unallocated_tail.usage_interval().end(),
        "2004-03-01T01:00:00Z"
    );
    assert_eq!(
        unallocated_tail.usage_amount().scaled_units(),
        -25_000_000_000
    );
    assert_eq!(unallocated_tail.amount().scaled_units(), -1_250_000_000);
    assert_eq!(unallocated_tail.currency(), Currency::USD);
    assert_eq!(unallocated_tail.resource_id(), None);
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

    let leap_day_billing_start = Cur2ExportRow {
        bill_billing_period_start_date: Some("2000-02-29T00:00:00Z"),
        usage_start: Some("2000-02-28T23:00:00Z"),
        usage_end: Some("2000-02-29T00:00:00Z"),
        ..row(30, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&leap_day_billing_start),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 30,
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
    assert_eq!(
        normalized.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(normalized.resource_id(), None);
    assert_eq!(normalized.usage_amount().scaled_units(), -12_500_000_000);
    assert_eq!(normalized.amount().scaled_units(), -5_000_000_000);
}

#[test]
fn malformed_period_remains_rejected() {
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
        Err(Cur2AdapterError::InvalidUsageAmount {
            row_number: 42,
            source: PriceError::InvalidDecimal,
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
fn row_77_corrected_input_recovers_after_same_row_missing_amount_rejection() {
    let invalid_interval = Cur2ExportRow {
        usage_end: Some("2026-01-05T12:30:00.000Z"),
        ..row(77, Some("i-0123456789abcdef0"), "1", "0.01")
    };
    let interval_rejection = Cur2AdapterError::InvalidValue {
        row_number: 77,
        field: RequiredField::UsageEnd,
    };
    assert_eq!(adapt_cur2_row(&invalid_interval), Err(interval_rejection));

    let corrected = Cur2ExportRow {
        usage_end: Some("2026-01-05T12:31:00Z"),
        ..invalid_interval
    };
    let accepted = adapt_cur2_row(&corrected).expect("corrected row 77 is valid");
    assert_row_77_corrected_consumers(&accepted);
    let accepted_batch = adapt_cur2_rows(&[corrected]).expect("corrected row 77 batch");
    assert_eq!(accepted_batch, [accepted]);
    assert_row_77_corrected_consumers(&accepted_batch[0]);

    let missing_amount = Cur2ExportRow {
        amount: None,
        ..corrected
    };
    let amount_rejection = Cur2AdapterError::InvalidRequiredField {
        row_number: 77,
        field: RequiredField::Amount,
        state: FieldState::Missing,
    };
    for _ in 0..2 {
        assert_eq!(adapt_cur2_row(&missing_amount), Err(amount_rejection));
        assert_eq!(
            adapt_cur2_rows(&[corrected, missing_amount]),
            Err(amount_rejection)
        );

        let replayed = adapt_cur2_row(&corrected).expect("corrected row 77 replays");
        assert_eq!(replayed, accepted);
        assert_row_77_corrected_consumers(&replayed);
        let replayed_batch = adapt_cur2_rows(&[corrected]).expect("corrected row 77 batch replays");
        assert_eq!(replayed_batch, accepted_batch);
        assert_row_77_corrected_consumers(&replayed_batch[0]);
    }
}

fn assert_row_77_corrected_consumers(line: &Cur2Line<'_>) {
    assert_eq!(line.row_number(), 77);
    assert_eq!(line.line_item_type(), "Usage");
    assert_eq!(line.reservation_arn(), None);
    assert_eq!(line.usage_interval().start(), "2026-01-05T12:30:00Z");
    assert_eq!(line.usage_interval().end(), "2026-01-05T12:31:00Z");
    assert_eq!(line.amount().scaled_units(), 100_000_000);

    let charge = classify_cur_line(line);
    assert_eq!(charge.category(), ChargeCategory::Usage);
    let identity = normalize_cur_line(charge.line().normalized());
    assert!(matches!(
        identity,
        CurResourceIdentity::Matched(key)
            if key.resource_id().as_str() == "i-0123456789abcdef0"
                && key.account().as_str() == "210987654321"
                && key.region().as_str() == "us-east-1"
                && key.service().as_str() == "ec2"
    ));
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
fn usage_amount_overflow_and_decimal_faults_are_row_specific_without_changing_replay() {
    let accepted = row(82, Some("i-usage-overflow"), "1.25", "0.125");
    let accepted_batch = [accepted];
    let expected = adapt_cur2_rows(&accepted_batch).expect("accepted batch");
    assert_eq!(adapt_cur2_rows(&accepted_batch).as_ref(), Ok(&expected));

    for (row_number, usage_amount, source) in [
        (
            83,
            "17014118346046923173168730371.5884105728",
            PriceError::Overflow,
        ),
        (84, "0.00000000011", PriceError::TooPrecise),
        (85, "1e3", PriceError::InvalidDecimal),
    ] {
        let invalid = Cur2ExportRow {
            row_number,
            usage_amount: Some(usage_amount),
            ..accepted
        };
        let rejection = Cur2AdapterError::InvalidUsageAmount { row_number, source };
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[accepted, invalid]), Err(rejection));
        assert_eq!(adapt_cur2_rows(&accepted_batch).as_ref(), Ok(&expected));
    }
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
    assert_eq!(
        normalized.normalized().usage_account(),
        Some("210987654321")
    );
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
    let first_row = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-02-03T04:05:06Z"),
        usage_end: Some("2026-02-03T04:05:07Z"),
        ..row(1, Some("i-batch-first"), "2.5", "0.25")
    };
    let unallocated_tail = Cur2ExportRow {
        row_number: MAX_CUR2_ROWS,
        line_item_type: Some("SavingsPlanNegation"),
        bill_billing_period_start_date: Some("2026-03-01T00:00:00Z"),
        usage_start: Some("2026-03-31T23:59:59Z"),
        usage_end: Some("2026-04-01T00:00:00Z"),
        usage_amount: Some("-3.25"),
        amount: Some("-0.125"),
        resource_id: Some(""),
        ..template
    };
    let mut exact = vec![template; MAX_CUR2_ROWS];
    exact[0] = first_row;
    exact[MAX_CUR2_ROWS - 1] = unallocated_tail;
    let normalized = adapt_cur2_rows(&exact).expect("exact configured limit accepted");
    assert_eq!(normalized.len(), MAX_CUR2_ROWS);
    assert_eq!(normalized[0].row_number(), 1);
    assert_eq!(normalized[0].line_item_type(), "Usage");
    assert_eq!(normalized[0].normalized().payer_account(), "123456789012");
    assert_eq!(
        normalized[0].normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(normalized[0].normalized().region(), "us-east-1");
    assert_eq!(normalized[0].normalized().service(), "AmazonEC2");
    assert_eq!(normalized[0].normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(normalized[0].normalized().period(), "2026-02");
    assert_eq!(normalized[0].resource_id(), Some("i-batch-first"));
    assert_eq!(
        normalized[0].usage_interval().start(),
        "2026-02-03T04:05:06Z"
    );
    assert_eq!(normalized[0].usage_interval().end(), "2026-02-03T04:05:07Z");
    assert_eq!(normalized[0].usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(normalized[0].amount().scaled_units(), 2_500_000_000);
    assert_eq!(normalized[0].currency(), Currency::USD);

    let tail = normalized.last().expect("non-empty maximum-size batch");
    assert_eq!(tail.row_number(), MAX_CUR2_ROWS);
    assert_eq!(tail.line_item_type(), "SavingsPlanNegation");
    assert_eq!(tail.normalized().payer_account(), "123456789012");
    assert_eq!(tail.normalized().usage_account(), Some("210987654321"));
    assert_eq!(tail.normalized().region(), "us-east-1");
    assert_eq!(tail.normalized().service(), "AmazonEC2");
    assert_eq!(tail.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(tail.normalized().period(), "2026-03");
    assert_eq!(tail.usage_interval().start(), "2026-03-31T23:59:59Z");
    assert_eq!(tail.usage_interval().end(), "2026-04-01T00:00:00Z");
    assert_eq!(tail.usage_amount().scaled_units(), -32_500_000_000);
    assert_eq!(tail.amount().scaled_units(), -1_250_000_000);
    assert_eq!(tail.currency(), Currency::USD);
    assert_eq!(tail.resource_id(), None);

    let above = vec![template; MAX_CUR2_ROWS + 1];
    assert_eq!(adapt_cur2_rows(&above), Err(Cur2AdapterError::TooManyRows));
}

fn decimal() -> impl Strategy<Value = String> {
    (any::<i64>(), 0_u8..=10, 0_u64..10_000_000_000).prop_map(|(whole, scale, fraction)| {
        if scale == 0 {
            whole.to_string()
        } else {
            let digits = usize::from(scale);
            let converted_fraction = fraction.rem_euclid(10_u64.pow(u32::from(scale)));
            format!("{whole}.{converted_fraction:0digits$}")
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
            let parsed_whole: i128 = whole.parse().expect("generated whole number");
            let inner_fractional: i128 = if fractional.is_empty() {
                0
            } else {
                fractional.parse().expect("generated fractional digits")
            };
            let fraction_scale = 10_i128.pow(
                u32::try_from(fractional_digits).expect("bounded generated scale"),
            );
            let scaled = parsed_whole * 10_000_000_000 + inner_fractional * (10_000_000_000 / fraction_scale);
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
            Err(Cur2AdapterError::InvalidUsageAmount {
                row_number: 65,
                source: PriceError::TooPrecise,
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
