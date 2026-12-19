use super::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, FieldState, RequiredField, adapt_cur2_row,
    adapt_cur2_rows, valid,
};
use crate::prices::p01::Currency;

#[kani::proof]
#[kani::unwind(32)]
fn public_dispatch_reports_the_rejected_row_and_publishes_fresh_fee_evidence() {
    let row_number = 77 + usize::from(kani::any::<u8>() % 4);
    let mut rows = [
        Cur2ExportRow {
            row_number: 20,
            ..valid(Some("i-0123456789abcdef0"))
        },
        instant_fee(row_number, None, "0.01"),
    ];
    assert_dispatch(&rows, 100_000_000);

    let fault = kani::any::<u8>() % 4;
    let end_choice = kani::any::<u8>() % 4;
    let invalid_end = match end_choice {
        0 => "2026-01-05T12:00:60Z",
        1 => "2026-01-05T12:00:61Z",
        2 => "2026-01-05T12:00:62Z",
        _ => "2026-01-05T12:00:63Z",
    };
    let expected = reject_input(&mut rows[1], fault, invalid_end);
    assert_eq!(adapt_cur2_row(&rows[1]), Err(expected));
    assert_eq!(adapt_cur2_rows(&rows), Err(expected));

    let alternate = kani::any::<bool>();
    let (resource, amount, units) = if alternate {
        ("i-0123456789abcdef1", "0.03", 300_000_000)
    } else {
        ("i-0123456789abcdef2", "0.02", 200_000_000)
    };
    rows[1] = instant_fee(row_number, Some(resource), amount);
    assert_dispatch(&rows, units);

    kani::cover!(
        fault == 0 && row_number == 77 && !alternate,
        "row 77 recovers from missing cost"
    );
    kani::cover!(fault == 1, "row recovers from invalid billing timestamp");
    kani::cover!(fault == 2, "row recovers from invalid usage start syntax");
    kani::cover!(
        fault == 3 && end_choice == 0,
        "row recovers after second 60"
    );
    kani::cover!(
        fault == 3 && end_choice == 3 && row_number == 80 && alternate,
        "row 80 recovers after second 63"
    );
}

fn instant_fee<'a>(
    row_number: usize,
    resource: Option<&'a str>,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    const INSTANT: &str = "2026-01-05T12:00:59Z";
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Fee"),
        usage_start: Some(INSTANT),
        usage_end: Some(INSTANT),
        amount: Some(amount),
        ..valid(resource)
    }
}

fn reject_input<'a>(
    row: &mut Cur2ExportRow<'a>,
    fault: u8,
    invalid_end: &'a str,
) -> Cur2AdapterError {
    let field = match fault {
        0 => {
            row.line_item_type = Some("Usage");
            row.amount = None;
            return Cur2AdapterError::InvalidRequiredField {
                row_number: row.row_number,
                field: RequiredField::Amount,
                state: FieldState::Missing,
            };
        }
        1 => {
            row.bill_billing_period_start_date = Some("2026-13-01T00:00:00Z");
            RequiredField::BillingPeriodStartDate
        }
        2 => {
            row.usage_start = Some("2026-01-05 12:00:00Z");
            RequiredField::UsageStart
        }
        _ => {
            row.usage_end = Some(invalid_end);
            RequiredField::UsageEnd
        }
    };
    Cur2AdapterError::InvalidValue {
        row_number: row.row_number,
        field,
    }
}

fn assert_dispatch(rows: &[Cur2ExportRow<'_>; 2], fee_units: i128) {
    let single = adapt_cur2_row(&rows[1]).expect("valid fee must publish");
    assert_line(&single, &rows[1], fee_units);

    let batch = adapt_cur2_rows(rows).expect("valid batch must publish");
    let [prefix, fee] = batch.as_slice() else {
        panic!("batch must publish both rows in order");
    };
    assert_line(prefix, &rows[0], 2_500_000_000);
    assert_eq!(fee, &single);
}

fn assert_line(line: &Cur2Line<'_>, input: &Cur2ExportRow<'_>, amount_units: i128) {
    assert_eq!(line.row_number(), input.row_number);
    assert_eq!(Some(line.line_item_type()), input.line_item_type);
    assert_eq!(Some(line.usage_interval().start()), input.usage_start);
    assert_eq!(Some(line.usage_interval().end()), input.usage_end);
    assert_eq!(line.normalized().period(), "2026-01");
    assert_eq!(line.resource_id(), input.resource_id);
    assert_eq!(line.normalized().resource_id(), input.resource_id);
    assert_eq!(line.reservation_arn(), None);
    assert_eq!(line.usage_amount().scaled_units(), 10_000_000_000);
    assert_eq!(line.amount().scaled_units(), amount_units);
    assert_eq!(line.currency(), Currency::USD);
}
