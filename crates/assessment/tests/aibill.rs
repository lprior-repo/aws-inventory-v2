use inventory_assessment::finance::bill::{BillError, BillFile, BillReconciliation, reconcile_bill};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, FieldState, RequiredField, adapt_cur2_row,
};
use inventory_assessment::prices::p01::{Currency, Money};

fn row<'a>(
    row_number: usize,
    line_item_type: &'a str,
    usage: &'a str,
    amount: &'a str,
    currency: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some(usage),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some(currency),
        resource_id: None,
    }
}

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 billing fixture")
}

fn assert_distinct_totals(
    first: &Cur2ExportRow<'_>,
    second: &Cur2ExportRow<'_>,
    first_month: u8,
    second_month: u8,
    second_currency: Currency,
) {
    let lines = [adapt(first), adapt(second)];
    let files = [BillFile::new("billing-key-dimension", &lines)];
    let result = reconcile_bill(&files).expect("distinct billing keys reconcile separately");

    assert_eq!(result.line_count(), 2);
    assert_eq!(result.totals().len(), 2);
    for (expected, charge, currency, month) in [
        (first, 10_000_000_000, Currency::USD, first_month),
        (second, 20_000_000_000, second_currency, second_month),
    ] {
        let total = result
            .totals()
            .iter()
            .find(|total| total.charges() == Money::new(charge, currency))
            .expect("each key retains its exact charge total");
        let key = total.key();
        assert_eq!(key.payer_account(), expected.payer_account.unwrap());
        assert_eq!(key.usage_account(), expected.usage_account.unwrap());
        assert_eq!(key.region(), expected.region.unwrap());
        assert_eq!(key.service(), expected.service.unwrap());
        assert_eq!(key.usage(), expected.usage.unwrap());
        assert_eq!(key.period().year(), 2026);
        assert_eq!(key.period().month(), month);
        assert_eq!(key.currency(), currency);
        assert_eq!(key.resource_id(), expected.resource_id);
        assert_eq!(total.charges(), Money::new(charge, currency));
        assert_eq!(total.credits(), Money::new(0, currency));
        assert_eq!(total.net(), Money::new(charge, currency));
    }
}

#[test]
fn reconciliation_is_invariant_to_file_order() {
    let first_row = row(1, "Usage", "Compute", "1.2500000000", "USD");
    let second_row = row(2, "Credit", "Compute", "-0.2500000000", "USD");
    let third_row = row(3, "Usage", "Storage", "2.0000000000", "USD");
    let first_lines = [adapt(&first_row)];
    let second_lines = [adapt(&second_row)];
    let third_lines = [adapt(&third_row)];
    let forward_files = [
        BillFile::new("part-a", &first_lines),
        BillFile::new("part-b", &second_lines),
        BillFile::new("part-c", &third_lines),
    ];
    let reverse_files = [
        BillFile::new("part-c", &third_lines),
        BillFile::new("part-b", &second_lines),
        BillFile::new("part-a", &first_lines),
    ];

    let forward = reconcile_bill(&forward_files).expect("valid files reconcile");
    let reverse = reconcile_bill(&reverse_files).expect("reordered valid files reconcile");

    assert_eq!(forward, reverse);
    assert_eq!(forward.file_count(), 3);
    assert_eq!(forward.line_count(), 3);
}

#[test]
fn reconciliation_is_invariant_to_line_order_within_a_file() {
    let first_row = row(1, "Usage", "Compute", "2.0000000000", "USD");
    let second_row = row(2, "Credit", "Compute", "-0.5000000000", "USD");
    let third_row = row(3, "Usage", "Compute", "1.2500000000", "USD");
    let first_line = adapt(&first_row);
    let second_line = adapt(&second_row);
    let third_line = adapt(&third_row);
    let forward_lines = [first_line, second_line, third_line];
    let reverse_lines = [third_line, second_line, first_line];
    let forward_files = [BillFile::new("ordered-lines", &forward_lines)];
    let reverse_files = [BillFile::new("ordered-lines", &reverse_lines)];

    let forward = reconcile_bill(&forward_files).expect("valid lines reconcile");
    let reverse = reconcile_bill(&reverse_files).expect("reordered valid lines reconcile");

    assert_eq!(forward, reverse);
    assert_eq!(forward.line_count(), 3);
    assert_eq!(forward.totals().len(), 1);
    assert_eq!(forward.totals()[0].charges(), Money::new(32_500_000_000, Currency::USD));
    assert_eq!(forward.totals()[0].credits(), Money::new(-5_000_000_000, Currency::USD));
    assert_eq!(forward.totals()[0].net(), Money::new(27_500_000_000, Currency::USD));
}

#[test]
fn each_billing_key_dimension_keeps_its_own_exact_total() {
    let baseline = row(1, "Usage", "Compute", "1.0000000000", "USD");
    let payer = Cur2ExportRow {
        payer_account: Some("123456789013"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &payer, 1, 1, Currency::USD);

    let usage_account = Cur2ExportRow {
        usage_account: Some("210987654322"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &usage_account, 1, 1, Currency::USD);

    let region = Cur2ExportRow {
        region: Some("us-west-2"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &region, 1, 1, Currency::USD);

    let service = Cur2ExportRow {
        service: Some("AmazonS3"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &service, 1, 1, Currency::USD);

    let usage = Cur2ExportRow {
        usage: Some("TimedStorage-ByteHrs"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &usage, 1, 1, Currency::USD);

    let period = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &period, 1, 2, Currency::USD);

    let currency = Cur2ExportRow {
        currency: Some("EUR"),
        ..row(2, "Usage", "Compute", "2.0000000000", "EUR")
    };
    assert_distinct_totals(&baseline, &currency, 1, 1, Currency::EUR);

    let resource_id = Cur2ExportRow {
        resource_id: Some("i-1234567890abcdef0"),
        ..row(2, "Usage", "Compute", "2.0000000000", "USD")
    };
    assert_distinct_totals(&baseline, &resource_id, 1, 1, Currency::USD);
}

#[test]
fn missing_currency_returns_exact_error_and_later_valid_bill_reconciles() {
    let missing_currency = Cur2ExportRow {
        row_number: 93,
        currency: None,
        ..row(93, "Usage", "APICall", "0.7500000000", "USD")
    };
    assert_eq!(
        adapt_cur2_row(&missing_currency),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 93,
            field: RequiredField::Currency,
            state: FieldState::Missing,
        }),
    );

    let valid_row = row(94, "Usage", "APICall", "0.7500000000", "USD");
    let line = adapt(&valid_row);
    assert_eq!(line.resource_id(), None);
    let result = reconcile_bill(&[BillFile::new("valid-after-missing-currency", &[line])])
        .expect("valid bill reconciles after the invalid row");

    assert_eq!(result.file_count(), 1);
    assert_eq!(result.line_count(), 1);
    assert_eq!(result.totals().len(), 1);
    let total = result.totals()[0];
    assert_eq!(total.key().payer_account(), "123456789012");
    assert_eq!(total.key().usage_account(), "210987654321");
    assert_eq!(total.key().region(), "us-east-1");
    assert_eq!(total.key().service(), "AmazonEC2");
    assert_eq!(total.key().usage(), "APICall");
    assert_eq!(total.key().period().year(), 2026);
    assert_eq!(total.key().period().month(), 1);
    assert_eq!(total.key().currency(), Currency::USD);
    assert_eq!(total.key().resource_id(), None);
    assert_eq!(total.charges(), Money::new(7_500_000_000, Currency::USD));
    assert_eq!(total.credits(), Money::new(0, Currency::USD));
    assert_eq!(total.net(), Money::new(7_500_000_000, Currency::USD));
}

#[test]
fn exact_charges_credits_and_currency_totals_are_conserved() {
    let usd_charge = row(1, "Usage", "Compute", "1.2300000000", "USD");
    let usd_credit = row(2, "Credit", "Compute", "-0.2300000000", "USD");
    let eur_charge = row(3, "Usage", "Compute", "4.5000000000", "EUR");
    let lines = [adapt(&usd_charge), adapt(&usd_credit), adapt(&eur_charge)];
    let files = [BillFile::new("multi-currency", &lines)];
    let result = reconcile_bill(&files).expect("valid signed amounts and currencies reconcile");

    assert_eq!(result.line_count(), 3);
    assert_eq!(result.totals().len(), 2);
    let eur_total = result
        .totals()
        .iter()
        .find(|total| total.key().currency() == Currency::EUR)
        .expect("EUR total is retained separately");
    let usd_total = result
        .totals()
        .iter()
        .find(|total| total.key().currency() == Currency::USD)
        .expect("USD total is retained separately");

    assert_eq!(eur_total.key().resource_id(), None);
    assert_eq!(eur_total.charges(), Money::new(45_000_000_000, Currency::EUR));
    assert_eq!(eur_total.credits(), Money::new(0, Currency::EUR));
    assert_eq!(eur_total.net(), Money::new(45_000_000_000, Currency::EUR));
    assert_eq!(usd_total.key().resource_id(), None);
    assert_eq!(usd_total.charges(), Money::new(12_300_000_000, Currency::USD));
    assert_eq!(usd_total.credits(), Money::new(-2_300_000_000, Currency::USD));
    assert_eq!(usd_total.net(), Money::new(10_000_000_000, Currency::USD));
}

#[test]
fn conflicting_duplicate_file_ids_reject_and_a_later_bill_recovers() {
    let accepted_row = row(1, "Usage", "Compute", "1.0000000000", "USD");
    let conflicting_row = row(2, "Usage", "Compute", "9.0000000000", "USD");
    let accepted_lines = [adapt(&accepted_row)];
    let conflicting_lines = [adapt(&conflicting_row)];
    let accepted_files = [BillFile::new("reused-id", &accepted_lines)];
    let accepted = reconcile_bill(&accepted_files).expect("initial bill is valid");
    let conflicting_files = [
        BillFile::new("reused-id", &accepted_lines),
        BillFile::new("reused-id", &conflicting_lines),
    ];
    let rejected = reconcile_bill(&conflicting_files);

    assert_eq!(accepted.line_count(), 1);
    assert_eq!(accepted.totals()[0].net(), Money::new(10_000_000_000, Currency::USD));
    assert_eq!(
        rejected,
        Err(BillError::DuplicateFileId { file_id: "reused-id" }),
    );

    let recovery_row = row(3, "Credit", "Recovery", "-0.3333333333", "EUR");
    let recovery_lines = [adapt(&recovery_row)];
    let recovery_files = [BillFile::new("recovered-id", &recovery_lines)];
    let recovered: BillReconciliation<'_> =
        reconcile_bill(&recovery_files).expect("a fresh bill succeeds after duplicate rejection");

    assert_eq!(recovered.file_count(), 1);
    assert_eq!(recovered.line_count(), 1);
    assert_eq!(recovered.totals().len(), 1);
    assert_eq!(recovered.totals()[0].key().usage(), "Recovery");
    assert_eq!(recovered.totals()[0].key().resource_id(), None);
    assert_eq!(recovered.totals()[0].charges(), Money::new(0, Currency::EUR));
    assert_eq!(recovered.totals()[0].credits(), Money::new(-3_333_333_333, Currency::EUR));
    assert_eq!(recovered.totals()[0].net(), Money::new(-3_333_333_333, Currency::EUR));
}
