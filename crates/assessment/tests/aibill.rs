use inventory_assessment::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillExport, BillFile, BillReconciliation,
    reconcile_bill, reconcile_bill_exports,
};
use inventory_assessment::finance::bill::BillError;
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField, adapt_cur2_row,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError};

fn assert_total_for(
    result: &BillReconciliation<'_, '_>,
    matches: impl Fn(inventory_assessment::finance::bill::BillKey<'_>) -> bool,
    expected_units: i128,
) {
    let total = result
        .totals()
        .iter()
        .find(|total| matches(total.key()))
        .expect("each billing dimension has its own total");
    assert_eq!(total.net().scaled_units(), expected_units);
}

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
fn production_export_boundary_preserves_per_export_row_identity_and_unknown_derivation() {
    let first_rows = [
        row(11, "Usage", "Compute", "12.3000000000", "USD"),
        row(12, "Credit", "Compute", "-2.3000000000", "USD"),
    ];
    let second_rows = [row(21, "Usage", "APICall", "3.0000000000", "USD")];
    let exports = [
        BillExport::new("export-a", &first_rows),
        BillExport::new("export-b", &second_rows),
    ];
    let result = reconcile_bill_exports(&exports).expect("production boundary validates and reconciles exports");

    assert_eq!(result.file_count(), 2);
    assert_eq!(result.line_count(), 3);
    assert_eq!(result.source_evidence().len(), 2);
    assert_eq!(result.source_rows(0).map(|(_, rows)| rows), Some(&[11, 12][..]));
    assert_eq!(result.source_rows(1).map(|(_, rows)| rows), Some(&[21][..]));
    let api_total = result.totals().iter().find(|total| total.key().usage() == "APICall")
        .expect("API charge has a published ledger total");
    assert_eq!(api_total.key().resource_id(), None);
    assert_eq!(api_total.net().scaled_units(), 30_000_000_000);
    let api_contribution = result.contributions().iter()
        .find(|contribution| contribution.key().usage() == "APICall")
        .expect("API charge retains its source row");
    assert_eq!(api_contribution.source_file_id(), "export-b");
    assert_eq!(api_contribution.source_file_index(), 1);
    assert_eq!(api_contribution.source_line().row_number(), 21);
    assert_eq!(api_contribution.source_line_index(), 0);
}

#[test]
fn empty_file_requires_authenticated_source_and_missing_input_stays_distinct() {
    let rows: [Cur2ExportRow<'static>; 0] = [];
    let unauthenticated = BillFile::ingest("unauthenticated-empty", &rows)
        .expect("an empty candidate can be represented but cannot prove an export");
    assert_eq!(
        reconcile_bill(&[unauthenticated]),
        Err(BillError::UnauthenticatedEmptyFile { file_index: 0 }),
    );

    let empty_export = [BillExport::new("unauthenticated-empty", &rows)];
    assert_eq!(
        reconcile_bill_exports(&empty_export),
        Err(BillError::UnauthenticatedEmptyFile { file_index: 0 }),
    );

    let no_files: [BillFile<'static, 'static>; 0] = [];
    assert_eq!(reconcile_bill(&no_files), Err(BillError::EmptyInput));
    let no_exports: [BillExport<'static, 'static, 'static>; 0] = [];
    assert_eq!(reconcile_bill_exports(&no_exports), Err(BillError::EmptyInput));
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
    assert_eq!(reconciliation.status(), BillCalculationStatus::ProvisionalUnverified);
    assert_eq!(reconciliation.totals().len(), 1);
    assert_eq!(
        reconciliation.totals()[0].net(),
        Money::new(123_000_000_000, Currency::USD),
    );
}

#[test]
fn production_export_boundary_rejects_reused_source_path_with_changed_data() {
    let first = [row(1, "Usage", "Compute", "1.0000000000", "USD")];
    let changed = [row(1, "Usage", "Compute", "2.0000000000", "USD")];
    let exports = [
        BillExport::new("same-path", &first),
        BillExport::new("same-path", &changed),
    ];

    let expected = Err(BillError::DuplicateFileId { file_id: "same-path" });
    assert_eq!(reconcile_bill_exports(&exports), expected);
    let [first, second] = exports;
    let reversed = [second, first];
    assert_eq!(reconcile_bill_exports(&reversed), expected);
}

#[test]
fn duplicate_export_error_selection_is_stable_when_exports_are_reordered() {
    let rows = [row(1, "Usage", "Compute", "1.0000000000", "USD")];
    let exports = [
        BillExport::new("alpha", &rows),
        BillExport::new("beta", &rows),
    ];
    let expected = Err(BillError::DuplicateSourceChecksum { file_id: "beta" });

    assert_eq!(reconcile_bill_exports(&exports), expected);
    let [first, second] = exports;
    let reversed = [second, first];
    assert_eq!(reconcile_bill_exports(&reversed), expected);
}

#[test]
fn equal_amounts_at_distinct_source_rows_remain_distinct_contributions() {
    let first = row(1, "Usage", "Compute", "4.0000000000", "USD");
    let second = row(2, "Usage", "Compute", "4.0000000000", "USD");
    let rows = [first, second];
    let export = BillExport::new("repeated-amounts", &rows);
    let exports = [export];
    let result = reconcile_bill_exports(&exports).expect("separate source rows remain billable");

    assert_eq!(result.totals().len(), 1);
    assert_eq!(result.totals()[0].net().scaled_units(), 80_000_000_000);
    assert_eq!(result.source_rows(0).map(|(_, rows)| rows), Some(&[1, 2][..]));
    assert_eq!(result.contributions().len(), 2);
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
fn reconciliation_publishes_each_ordered_charge_credit_group_once() {
    let rows = [
        row(1, "Usage", "APICall", "8.0000000000", "USD"),
        row(2, "Credit", "APICall", "-3.0000000000", "USD"),
        row(3, "Usage", "TimedStorage-ByteHrs", "5.0000000000", "USD"),
        row(4, "Credit", "TimedStorage-ByteHrs", "-2.0000000000", "USD"),
    ];
    let result = reconcile_bill_exports(&[BillExport::new("ordered-groups", &rows)])
        .expect("valid CUR rows reconcile in independently published groups");

    assert_eq!(result.contributions().len(), rows.len());
    assert_eq!(result.totals().len(), 2);
    let expected = [
        ("APICall", 80_000_000_000, -30_000_000_000, 50_000_000_000, 2, 1),
        (
            "TimedStorage-ByteHrs",
            50_000_000_000,
            -20_000_000_000,
            30_000_000_000,
            4,
            3,
        ),
    ];
    let mut next_start = 0;
    for (total_index, (usage, charges, credits, net, credit_row, charge_row)) in
        expected.into_iter().enumerate()
    {
        let (total, contributions) = result
            .total_contributions(total_index)
            .expect("every published total points at its contribution group");
        assert_eq!(total.key().usage(), usage);
        assert_eq!(total.charges().scaled_units(), charges);
        assert_eq!(total.credits().scaled_units(), credits);
        assert_eq!(total.net().scaled_units(), net);
        assert_eq!(total.contribution_start(), next_start);
        assert_eq!(total.contribution_end(), next_start + contributions.len());
        assert_eq!(contributions.len(), 2);
        assert_eq!(contributions[0].key(), total.key());
        assert_eq!(contributions[1].key(), total.key());
        assert_eq!(contributions[0].source_line().row_number(), credit_row);
        assert_eq!(contributions[1].source_line().row_number(), charge_row);
        assert_eq!(contributions[0].source_line_index(), credit_row - 1);
        assert_eq!(contributions[1].source_line_index(), charge_row - 1);
        next_start = total.contribution_end();
    }
    assert_eq!(next_start, result.contributions().len());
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
fn reconciliation_separates_each_billing_key_axis_with_signed_totals() {
    let base = row(1, "Usage", "BaseUsage", "100.0000000000", "USD");
    let payer = Cur2ExportRow {
        payer_account: Some("111111111112"),
        line_item_type: Some("Credit"),
        amount: Some("-20.0000000000"),
        ..row(2, "Credit", "BaseUsage", "-20.0000000000", "USD")
    };
    let account = Cur2ExportRow {
        usage_account: Some("222222222223"),
        amount: Some("7.0000000000"),
        ..row(3, "Usage", "BaseUsage", "7.0000000000", "USD")
    };
    let region = Cur2ExportRow {
        region: Some("eu-west-1"),
        line_item_type: Some("Credit"),
        amount: Some("-4.0000000000"),
        ..row(4, "Credit", "BaseUsage", "-4.0000000000", "USD")
    };
    let service = Cur2ExportRow {
        service: Some("AmazonS3"),
        amount: Some("11.0000000000"),
        ..row(5, "Usage", "BaseUsage", "11.0000000000", "USD")
    };
    let usage = Cur2ExportRow {
        usage: Some("OtherUsage"),
        line_item_type: Some("Credit"),
        amount: Some("-3.0000000000"),
        ..row(6, "Credit", "BaseUsage", "-3.0000000000", "USD")
    };
    let period = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        amount: Some("5.0000000000"),
        ..row(7, "Usage", "BaseUsage", "5.0000000000", "USD")
    };
    let currency = Cur2ExportRow {
        currency: Some("EUR"),
        line_item_type: Some("Credit"),
        amount: Some("-2.0000000000"),
        ..row(8, "Credit", "BaseUsage", "-2.0000000000", "EUR")
    };
    let resource = Cur2ExportRow {
        resource_id: Some("i-123"),
        amount: Some("13.0000000000"),
        ..row(9, "Usage", "BaseUsage", "13.0000000000", "USD")
    };
    let api = row(10, "Usage", "APICall", "3.0000000000", "USD");
    let rows = [base, payer, account, region, service, usage, period, currency, resource, api];
    let file = BillFile::ingest("dimension-ledger", &rows).expect("all independent rows adapt");
    let result = reconcile_bill(&[file]).expect("each key dimension reconciles independently");

    assert_eq!(result.totals().len(), 10);
    assert_total_for(&result, |key| key.payer_account() == "123456789012"
        && key.usage_account() == Some("210987654321") && key.service() == "AmazonEC2"
        && key.usage() == "BaseUsage" && key.period().month() == 1
        && key.currency() == Currency::USD && key.region() == "us-east-1"
        && key.resource_id().is_none(), 1_000_000_000_000);
    assert_total_for(&result, |key| key.payer_account() == "111111111112", -200_000_000_000);
    assert_total_for(&result, |key| key.usage_account() == Some("222222222223"), 70_000_000_000);
    assert_total_for(&result, |key| key.region() == "eu-west-1", -40_000_000_000);
    assert_total_for(&result, |key| key.service() == "AmazonS3", 110_000_000_000);
    assert_total_for(&result, |key| key.usage() == "OtherUsage", -30_000_000_000);
    assert_total_for(&result, |key| key.period().month() == 2, 50_000_000_000);
    assert_total_for(&result, |key| key.currency() == Currency::EUR, -20_000_000_000);
    assert_total_for(&result, |key| key.resource_id() == Some("i-123"), 130_000_000_000);
    assert_total_for(&result, |key| key.usage() == "APICall" && key.resource_id().is_none(), 30_000_000_000);
}

#[test]
fn duplicate_delivery_rejects_and_replays_exactly_at_the_export_consumer() {
    let charge = row(1, "Usage", "Compute", "12.0000000000", "USD");
    let credit = row(2, "Credit", "Compute", "-2.0000000000", "USD");
    let unallocated = row(3, "Usage", "APICall", "3.0000000000", "USD");
    let delivered_rows = [charge, credit, unallocated];
    let original = [BillExport::new("cur-export", &delivered_rows)];
    let accepted = reconcile_bill_exports(&original).expect("valid delivery reconciles provisionally");

    assert_eq!(accepted.status(), BillCalculationStatus::ProvisionalUnverified);
    assert_eq!(accepted.line_count(), 3);
    assert_eq!(accepted.source_evidence().len(), 1);
    assert!(accepted.totals().iter().any(|total| {
        total.key().usage() == "APICall"
            && total.key().resource_id().is_none()
            && total.net().scaled_units() == 30_000_000_000
    }));

    let renamed = [BillExport::new("retry-cur-export", &delivered_rows)];
    assert_eq!(
        reconcile_bill_exports(&[original[0], renamed[0]]),
        Err(BillError::DuplicateSourceChecksum {
            file_id: "retry-cur-export",
        })
    );
    let replayed = reconcile_bill_exports(&original).expect("exact replay is deterministic");
    assert_eq!(replayed, accepted);

    let changed_rows = [
        row(1, "Usage", "Compute", "13.0000000000", "USD"),
        credit,
        unallocated,
    ];
    let changed = [BillExport::new("changed-cur-export", &changed_rows)];
    let changed_result = reconcile_bill_exports(&changed)
        .expect("changed source under a fresh file ID remains provisional");
    assert_ne!(
        accepted.source_evidence()[0].content_checksum(),
        changed_result.source_evidence()[0].content_checksum(),
    );
    assert_ne!(changed_result, accepted);
    assert_eq!(changed_result.status(), BillCalculationStatus::ProvisionalUnverified);
    assert!(changed_result.totals().iter().any(|total| {
        total.key().usage() == "Compute" && total.net().scaled_units() == 110_000_000_000
    }));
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
