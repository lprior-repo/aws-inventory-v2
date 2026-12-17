use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, MAX_CUR2_AMOUNT_BYTES, MAX_CUR2_IDENTITY_BYTES,
    MAX_CUR2_INTERVAL_BYTES, MAX_CUR2_ROWS, adapt_cur2_row, adapt_cur2_rows,
};
use inventory_assessment::finance::cur_line::{CurField, CurParseError};
use inventory_assessment::prices::p01::{Currency, PriceError};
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
fn ordered_batch_survives_mixed_batch_rejection_and_replay() {
    let allocated = row(17, Some("i-0123456789abcdef0"), "2.25", "-0.125");
    let unallocated = Cur2ExportRow {
        line_item_type: Some("SavingsPlanNegation"),
        usage_amount: Some("-1"),
        amount: Some("-0.5"),
        resource_id: Some(""),
        ..row(18, None, "1", "1")
    };
    let inputs = [allocated, unallocated];
    let first = adapt_cur2_rows(&inputs).expect("valid ordered batch");
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].row_number(), 17);
    assert_eq!(first[0].resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(first[0].currency(), Currency::USD);
    assert_eq!(first[0].amount().scaled_units(), -1_250_000_000);
    assert_eq!(first[1].row_number(), 18);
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
    assert_eq!(
        adapt_cur2_rows(&[inputs[0], invalid, inputs[1]]),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 19,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::Amount,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Missing,
        })
    );
    assert_eq!(adapt_cur2_rows(&inputs).expect("replayed ordered batch"), first);
}

#[test]
fn invalid_required_amount_after_success_has_row_error_and_publishes_no_batch() {
    let accepted = row(3, Some("i-valid"), "1", "1.25");
    assert_eq!(adapt_cur2_row(&accepted).map(|line| line.amount().scaled_units()), Ok(12_500_000_000));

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
        (Cur2ExportRow { line_item_type: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType),
        (Cur2ExportRow { bill_billing_period_start_date: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate),
        (Cur2ExportRow { usage_start: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::UsageStart),
        (Cur2ExportRow { usage_end: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::UsageEnd),
        (Cur2ExportRow { usage_amount: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::UsageAmount),
        (Cur2ExportRow { amount: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::Amount),
        (Cur2ExportRow { currency: None, ..valid }, inventory_assessment::finance::cur2_adapter::RequiredField::Currency),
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
    let empty_type = Cur2ExportRow { line_item_type: Some(""), ..valid };
    assert_eq!(
        adapt_cur2_row(&empty_type).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType,
            state: inventory_assessment::finance::cur2_adapter::FieldState::Empty,
        })
    );
    let too_long_type_text = "x".repeat(MAX_CUR2_IDENTITY_BYTES + 1);
    let too_long_type = Cur2ExportRow { line_item_type: Some(&too_long_type_text), ..valid };
    assert_eq!(
        adapt_cur2_row(&too_long_type).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::LineItemType,
            state: inventory_assessment::finance::cur2_adapter::FieldState::TooLong,
        })
    );
    let too_long_start_text = "x".repeat(MAX_CUR2_INTERVAL_BYTES + 1);
    let too_long_start = Cur2ExportRow { usage_start: Some(&too_long_start_text), ..valid };
    assert_eq!(
        adapt_cur2_row(&too_long_start).err(),
        Some(Cur2AdapterError::InvalidRequiredField {
            row_number: 22,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::UsageStart,
            state: inventory_assessment::finance::cur2_adapter::FieldState::TooLong,
        })
    );
    let too_long_amount_text = "1".repeat(MAX_CUR2_AMOUNT_BYTES + 1);
    let too_long_amount = Cur2ExportRow { amount: Some(&too_long_amount_text), ..valid };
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
fn malformed_billing_period_start_date_is_rejected_with_row_context() {
    let input = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-02T00:00:00Z"),
        ..row(29, None, "1", "1")
    };
    assert_eq!(
        adapt_cur2_row(&input),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 29,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate,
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
}

#[test]
fn malformed_impossible_and_reversed_usage_intervals_are_row_specific() {
    use inventory_assessment::finance::cur2_adapter::RequiredField;

    for (input, field) in [
        (
            Cur2ExportRow { usage_start: Some("2026-01junk"), ..row(33, None, "1", "1") },
            RequiredField::UsageStart,
        ),
        (
            Cur2ExportRow { usage_end: Some("x"), ..row(34, None, "1", "1") },
            RequiredField::UsageEnd,
        ),
        (
            Cur2ExportRow { usage_start: Some("2026-02-30T00:00:00Z"), ..row(35, None, "1", "1") },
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
    assert_eq!(normalized.usage_amount().scaled_units(), -12_500_000_000);
    assert_eq!(normalized.amount().scaled_units(), -5_000_000_000);
}

#[test]
fn underlying_required_identity_and_period_errors_keep_the_cur_row_number() {
    let no_payer = Cur2ExportRow { payer_account: None, ..row(31, None, "1", "1") };
    assert_eq!(
        adapt_cur2_row(&no_payer).err(),
        Some(Cur2AdapterError::Normalization {
            row_number: 31,
            source: CurParseError::EmptyField(CurField::PayerAccount),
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
            field: inventory_assessment::finance::cur2_adapter::RequiredField::BillingPeriodStartDate,
        })
    );
}

#[test]
fn malformed_amount_usage_and_interval_are_rejected_with_row_context() {
    let invalid_cost = Cur2ExportRow { amount: Some("1e3"), ..row(41, None, "1", "1") };
    assert_eq!(
        adapt_cur2_row(&invalid_cost).err(),
        Some(Cur2AdapterError::Normalization {
            row_number: 41,
            source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
        })
    );
    let invalid_usage = Cur2ExportRow { usage_amount: Some("not-a-number"), ..row(42, None, "1", "1") };
    assert_eq!(
        adapt_cur2_row(&invalid_usage),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 42,
            field: inventory_assessment::finance::cur2_adapter::RequiredField::UsageAmount,
        })
    );
    let missing_interval = Cur2ExportRow { usage_end: Some(""), ..row(43, None, "1", "1") };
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
fn exact_required_field_byte_limits_are_accepted() {
    let max_identity = "x".repeat(MAX_CUR2_IDENTITY_BYTES);
    let max_interval_start = format!(
        "2026-01-05T12:30:00.{}Z",
        "0".repeat(MAX_CUR2_INTERVAL_BYTES - 21)
    );
    let max_interval_end = max_interval_start.clone();
    let max_amount = "0".repeat(MAX_CUR2_AMOUNT_BYTES);
    let input = Cur2ExportRow {
        line_item_type: Some(&max_identity),
        payer_account: Some(&max_identity),
        usage_account: Some(&max_identity),
        region: Some(&max_identity),
        service: Some(&max_identity),
        usage: Some(&max_identity),
        usage_start: Some(&max_interval_start),
        usage_end: Some(&max_interval_end),
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        usage_amount: Some(&max_amount),
        amount: Some(&max_amount),
        ..row(51, None, "0", "0")
    };
    let normalized = adapt_cur2_row(&input).expect("each exact byte limit is accepted");
    assert_eq!(normalized.line_item_type(), max_identity);
    assert_eq!(normalized.usage_interval().start(), max_interval_start);
    assert_eq!(normalized.usage_interval().end(), max_interval_end);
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
    (any::<i64>(), 0u8..=10).prop_map(|(whole, scale)| {
        if scale == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{}", "0".repeat(usize::from(scale - 1)) + "1")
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
}
