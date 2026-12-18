use inventory_assessment::finance::bill::{BillEvidenceQualification, BillFile, reconcile_bill};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField, adapt_cur2_row,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError};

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

#[test]
fn bill_reconciliation_marks_adapter_valid_rows_without_authenticated_source() {
    let charge = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let file = BillFile::ingest("unverified-export", &[charge]).expect("valid row adapts");
    let reconciliation = reconcile_bill(&[file]).expect("pure ledger calculation remains usable");

    assert_eq!(
        reconciliation.evidence_qualification(),
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource,
    );
    assert_eq!(reconciliation.totals().len(), 1);
    assert_eq!(
        reconciliation.totals()[0].net(),
        Money::new(123_000_000_000, Currency::USD),
    );
}

#[test]
fn same_length_candidate_substitution_cannot_establish_source_authority() {
    let original = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let substituted = row(1, "Credit", "Compute", "-12.3000000000", "USD");
    let original_file =
        BillFile::ingest("candidate-export", &[original]).expect("original row adapts");
    let substituted_file =
        BillFile::ingest("candidate-export", &[substituted]).expect("substituted row adapts");
    let original_result = reconcile_bill(&[original_file]).expect("original ledger computes");
    let substituted_result = reconcile_bill(&[substituted_file])
        .expect("substituted candidate ledger remains computable");

    assert_eq!(
        original_result.evidence_qualification(),
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource,
    );
    assert_eq!(
        substituted_result.evidence_qualification(),
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource,
    );
    assert_eq!(
        original_result.totals()[0].net().scaled_units(),
        123_000_000_000
    );
    assert_eq!(
        substituted_result.totals()[0].net().scaled_units(),
        -123_000_000_000
    );
}

#[test]
fn full_width_charge_and_credit_reconcile_exactly_at_i128_bounds() {
    let maximum = row(
        1,
        "Usage",
        "Compute",
        "17014118346046923173168730371.5884105727",
        "USD",
    );
    let minimum = row(
        2,
        "Credit",
        "Compute",
        "-17014118346046923173168730371.5884105728",
        "USD",
    );
    let file = BillFile::ingest("full-width-export", &[maximum, minimum])
        .expect("both exact endpoint amounts adapt");
    let result = reconcile_bill(&[file]).expect("separate charge and credit totals fit i128");

    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].charges().scaled_units(), i128::MAX);
    assert_eq!(result.totals()[0].credits().scaled_units(), i128::MIN);
    assert_eq!(result.totals()[0].net().scaled_units(), -1);
}

#[test]
fn full_width_overflow_rejects_without_poisoning_a_later_call() {
    let maximum = row(
        1,
        "Usage",
        "Compute",
        "17014118346046923173168730371.5884105727",
        "USD",
    );
    let one = row(2, "Usage", "Compute", "0.0000000001", "USD");
    let overflow_file = BillFile::ingest("overflow-export", &[maximum, one])
        .expect("each source amount individually fits i128");

    assert_eq!(
        reconcile_bill(&[overflow_file]),
        Err(inventory_assessment::finance::bill::BillError::Amount(
            PriceError::Overflow,
        )),
    );

    let recovery = row(3, "Usage", "Compute", "0.0000000001", "USD");
    let recovery_file = BillFile::ingest("recovery-export", &[recovery])
        .expect("recovery row adapts independently");
    let result = reconcile_bill(&[recovery_file]).expect("independent call starts clean");
    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].net().scaled_units(), 1);
}

#[test]
fn full_width_credit_underflow_rejects_and_allows_recovery() {
    let minimum = row(
        1,
        "Credit",
        "Compute",
        "-17014118346046923173168730371.5884105728",
        "USD",
    );
    let one_more_credit = row(2, "Credit", "Compute", "-0.0000000001", "USD");
    let overflow_file = BillFile::ingest("credit-underflow-export", &[minimum, one_more_credit])
        .expect("both exact boundary credit amounts adapt independently");

    assert_eq!(
        reconcile_bill(&[overflow_file]),
        Err(inventory_assessment::finance::bill::BillError::Amount(
            PriceError::Overflow,
        )),
    );

    let recovery = row(3, "Credit", "Compute", "-0.0000000001", "USD");
    let recovery_file = BillFile::ingest("credit-recovery-export", &[recovery])
        .expect("recovery row adapts independently");
    let result = reconcile_bill(&[recovery_file]).expect("independent call starts clean");
    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].credits().scaled_units(), -1);
}

#[test]
fn adapter_preserves_api_charge_without_resource_id() {
    let api_charge = row(94, "Usage", "APICall", "0.7500000000", "USD");
    let line = adapt_cur2_row(&api_charge).expect("valid API charge adapts");

    assert_eq!(line.resource_id(), None);
    assert_eq!(line.amount(), Money::new(7_500_000_000, Currency::USD));
}
#[test]
fn bill_reconciles_signed_charge_and_credit_exactly() {
    let charge = row(1, "Usage", "Compute", "100.0000000000", "USD");
    let credit = row(2, "Credit", "Compute", "-20.0000000000", "USD");
    let file = BillFile::ingest("signed-ledger", &[charge, credit]).expect("rows adapt");
    let result = reconcile_bill(&[file]).expect("signed ledger reconciles");

    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].charges().scaled_units(), 1_000_000_000_000);
    assert_eq!(result.totals()[0].credits().scaled_units(), -200_000_000_000);
    assert_eq!(result.totals()[0].net().scaled_units(), 800_000_000_000);
}

#[test]
fn api_charge_without_resource_id_is_counted_in_reconciliation() {
    let api_charge = row(94, "Usage", "APICall", "3.0000000000", "USD");
    let file = BillFile::ingest("api-ledger", &[api_charge]).expect("row adapts");
    let result = reconcile_bill(&[file]).expect("API ledger reconciles");

    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].key().resource_id(), None);
    assert_eq!(result.totals()[0].net().scaled_units(), 30_000_000_000);
}

#[test]
fn missing_currency_is_rejected_with_exact_adapter_error() {
    let missing_currency = Cur2ExportRow {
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
}

#[test]
fn missing_amount_on_credit_is_rejected_with_exact_adapter_error() {
    let missing_credit_amount = Cur2ExportRow {
        amount: None,
        ..row(2, "Credit", "Compute", "-2.3000000000", "USD")
    };

    assert_eq!(
        adapt_cur2_row(&missing_credit_amount),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 2,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        }),
    );
}
