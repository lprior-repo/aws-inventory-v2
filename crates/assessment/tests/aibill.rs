use inventory_assessment::finance::bill::{
    BillError, BillExportEvidence, BillExportManifest, BillFile, BillReconciliation,
    bill_export_content_digest, reconcile_bill,
};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, FieldState, RequiredField, adapt_cur2_row,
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

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 billing fixture")
}

fn ingest_file<'rows, 'data>(
    file_id: &'rows str,
    source_export_rows: &[Cur2ExportRow<'data>],
    candidate_rows: &[Cur2ExportRow<'data>],
) -> BillFile<'rows, 'data> {
    let digest = bill_export_content_digest(source_export_rows)
        .expect("source fixture is within the export limit");
    let manifest = BillExportManifest::from_upstream(file_id, source_export_rows.len(), digest);
    let evidence = BillExportEvidence::verify(manifest, candidate_rows)
        .expect("candidate rows match the independently supplied full source export");
    BillFile::ingest(file_id, evidence)
        .expect("all valid billing rows match their source evidence")
}

fn assert_same_financial_totals(
    first: &BillReconciliation<'_>,
    second: &BillReconciliation<'_>,
) {
    assert_eq!(first.file_count(), second.file_count());
    assert_eq!(first.line_count(), second.line_count());
    assert_eq!(first.totals().len(), second.totals().len());
    for (left, right) in first.totals().iter().zip(second.totals()) {
        assert_eq!(left.key(), right.key());
        assert_eq!(left.charges(), right.charges());
        assert_eq!(left.credits(), right.credits());
        assert_eq!(left.net(), right.net());
    }
}

fn assert_source_coordinates(
    result: &BillReconciliation<'_>,
    files: &[BillFile<'_, '_>],
) {
    let expected = files
        .iter()
        .enumerate()
        .flat_map(|(file_index, file)| {
            (0..file.lines().len()).map(move |line_index| (file_index, line_index))
        })
        .collect::<std::collections::BTreeSet<_>>();
    let actual = result
        .contributions()
        .iter()
        .map(|contribution| {
            let source = files
                .get(contribution.source_file_index())
                .and_then(|file| file.lines().get(contribution.source_line_index()));
            assert_eq!(source.copied(), Some(contribution.source_line()));
            (contribution.source_file_index(), contribution.source_line_index())
        })
        .collect::<std::collections::BTreeSet<_>>();

    assert_eq!(result.line_count(), expected.len());
    assert_eq!(result.contributions().len(), expected.len());
    assert_eq!(actual, expected);
}

fn assert_distinct_totals(
    first: &Cur2ExportRow<'_>,
    second: &Cur2ExportRow<'_>,
    first_month: u8,
    second_month: u8,
    second_currency: Currency,
) {
    let rows = [*first, *second];
    let files = [ingest_file("billing-key-dimension", &rows, &rows)];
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
    let forward_files = [
        ingest_file("part-a", &[first_row], &[first_row]),
        ingest_file("part-b", &[second_row], &[second_row]),
        ingest_file("part-c", &[third_row], &[third_row]),
    ];
    let reverse_files = [
        ingest_file("part-c", &[third_row], &[third_row]),
        ingest_file("part-b", &[second_row], &[second_row]),
        ingest_file("part-a", &[first_row], &[first_row]),
    ];

    let forward = reconcile_bill(&forward_files).expect("valid files reconcile");
    let reverse = reconcile_bill(&reverse_files).expect("reordered valid files reconcile");

    assert_same_financial_totals(&forward, &reverse);
    assert_source_coordinates(&forward, &forward_files);
    assert_source_coordinates(&reverse, &reverse_files);
    assert_eq!(forward.file_count(), 3);
    assert_eq!(forward.line_count(), 3);
}

#[test]
fn reconciliation_is_invariant_to_line_order_within_a_file() {
    let first_row = row(1, "Usage", "Compute", "2.0000000000", "USD");
    let second_row = row(2, "Credit", "Compute", "-0.5000000000", "USD");
    let third_row = row(3, "Usage", "Compute", "1.2500000000", "USD");
    let forward_rows = [first_row, second_row, third_row];
    let reverse_rows = [third_row, second_row, first_row];
    let forward_files = [ingest_file("ordered-lines", &forward_rows, &forward_rows)];
    let reverse_files = [ingest_file("ordered-lines", &reverse_rows, &reverse_rows)];

    let forward = reconcile_bill(&forward_files).expect("valid lines reconcile");
    let reverse = reconcile_bill(&reverse_files).expect("reordered valid lines reconcile");

    assert_same_financial_totals(&forward, &reverse);
    assert_source_coordinates(&forward, &forward_files);
    assert_source_coordinates(&reverse, &reverse_files);
    assert_eq!(forward.line_count(), 3);
    assert_eq!(forward.totals().len(), 1);
    assert_eq!(forward.totals()[0].charges(), Money::new(32_500_000_000, Currency::USD));
    assert_eq!(forward.totals()[0].credits(), Money::new(-5_000_000_000, Currency::USD));
    assert_eq!(forward.totals()[0].net(), Money::new(27_500_000_000, Currency::USD));
}

#[test]
fn truncation_before_verification_is_rejected_and_full_source_recovers() {
    let charge = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let credit = row(2, "Credit", "Compute", "-2.3000000000", "USD");
    let complete_source = [charge, credit];
    let source_digest = bill_export_content_digest(&complete_source)
        .expect("the complete source is within the export limit");
    let manifest = BillExportManifest::from_upstream("partial-source", 2, source_digest);

    assert_eq!(
        BillExportEvidence::verify(manifest, &complete_source[..1]).map(|_| ()),
        Err(BillError::IncompleteIngestion {
            manifest_line_count: 2,
            ingested_line_count: 1,
        }),
    );

    let evidence = BillExportEvidence::verify(manifest, &complete_source)
        .expect("the complete source matches its independent manifest");
    let file = BillFile::ingest("partial-source", evidence)
        .expect("the complete source is ingested after rejecting its truncated prefix");
    let reconciliation = reconcile_bill(&[file]).expect("the complete bill reconciles");

    assert_eq!(reconciliation.line_count(), 2);
    assert_eq!(reconciliation.totals().len(), 1);
    assert_eq!(reconciliation.totals()[0].charges(), Money::new(123_000_000_000, Currency::USD));
    assert_eq!(reconciliation.totals()[0].credits(), Money::new(-23_000_000_000, Currency::USD));
    assert_eq!(reconciliation.totals()[0].net(), Money::new(100_000_000_000, Currency::USD));
}

#[test]
fn source_digest_binds_export_order_and_row_content() {
    let charge = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let credit = row(2, "Credit", "Compute", "-2.3000000000", "USD");
    let complete_source = [charge, credit];
    let digest = bill_export_content_digest(&complete_source)
        .expect("source fixture is within the export limit");
    let manifest = BillExportManifest::from_upstream("digest-source", 2, digest);

    let truncated_digest = bill_export_content_digest(&complete_source[..1])
        .expect("truncated source is within the export limit");
    assert_eq!(bill_export_content_digest(&complete_source), Ok(digest));
    assert_eq!(manifest.source_line_count(), 2);
    assert_eq!(manifest.content_digest(), digest);
    assert_ne!(digest, bill_export_content_digest(&complete_source[..1])
        .expect("the truncated source remains digestible"));
    assert_ne!(digest, truncated_digest);
    let reordered = [credit, charge];
    let reordered_digest = bill_export_content_digest(&reordered)
        .expect("reordered source is within the export limit");
    assert_ne!(digest, reordered_digest);
    let substituted = [charge, row(2, "Credit", "Compute", "-9.3000000000", "USD")];
    let substituted_digest = bill_export_content_digest(&substituted)
        .expect("substituted source is within the export limit");
    assert_ne!(digest, substituted_digest);
    let allocated_charge = Cur2ExportRow {
        resource_id: Some("i-1234567890abcdef0"),
        ..charge
    };
    let allocated_digest = bill_export_content_digest(&[allocated_charge, credit])
        .expect("resource-allocated source is within the export limit");
    assert_ne!(digest, allocated_digest);
    let wrong_count_manifest = BillExportManifest::from_upstream("digest-source", 1, digest);
    assert_eq!(
        BillExportEvidence::verify(wrong_count_manifest, &complete_source).map(|_| ()),
        Err(BillError::IncompleteIngestion {
            manifest_line_count: 1,
            ingested_line_count: 2,
        }),
    );
    let oversized_manifest =
        BillExportManifest::from_upstream("digest-source", 100_001, digest);
    assert_eq!(
        BillExportEvidence::verify(oversized_manifest, &[]).map(|_| ()),
        Err(BillError::TooManyLines),
    );
    assert_eq!(
        BillExportEvidence::verify(manifest, &complete_source[..1]).map(|_| ()),
        Err(BillError::IncompleteIngestion {
            manifest_line_count: 2,
            ingested_line_count: 1,
        }),
    );
    assert_eq!(
        BillExportEvidence::verify(manifest, &substituted).map(|_| ()),
        Err(BillError::SourceDigestMismatch),
    );
    assert_eq!(
        BillExportEvidence::verify(manifest, &reordered).map(|_| ()),
        Err(BillError::SourceDigestMismatch),
    );
    assert_eq!(
        BillExportEvidence::verify(manifest, &[allocated_charge, credit]).map(|_| ()),
        Err(BillError::SourceDigestMismatch),
    );
}

#[test]
fn substituted_rows_are_rejected_against_verified_full_export() {
    let charge = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let credit = row(2, "Credit", "Compute", "-2.3000000000", "USD");
    let complete_source = [charge, credit];
    let source_digest = bill_export_content_digest(&complete_source)
        .expect("the complete source is within the export limit");
    let manifest = BillExportManifest::from_upstream("substituted-source", 2, source_digest);
    let substituted_credit = row(2, "Credit", "Compute", "-9.3000000000", "USD");
    let substituted_input = [charge, substituted_credit];

    assert_eq!(
        BillExportEvidence::verify(manifest, &substituted_input).map(|_| ()),
        Err(BillError::SourceDigestMismatch),
    );

    let evidence = BillExportEvidence::verify(manifest, &complete_source)
        .expect("the complete source matches its independent manifest");
    let recovered_file = BillFile::ingest("substituted-source", evidence)
        .expect("the complete source remains ingestible after rejecting substituted rows");
    assert_eq!(recovered_file.lines().len(), 2);
}

#[test]
fn manifest_identity_is_bound_to_the_ingested_file() {
    let expected = [row(1, "Usage", "Compute", "1.2500000000", "USD")];
    let digest = bill_export_content_digest(&expected)
        .expect("source fixture is within the export limit");
    let manifest = BillExportManifest::from_upstream("authoritative-file", 1, digest);
    let evidence = BillExportEvidence::verify(manifest, &expected)
        .expect("candidate rows match the independent file manifest");

    assert_eq!(
        BillFile::ingest("different-file", evidence),
        Err(BillError::ManifestIdentityMismatch),
    );
}

#[test]
fn empty_evidence_is_rejected_and_fresh_bills_recover() {
    let accepted_row = row(1, "Usage", "Compute", "1.0000000000", "USD");
    let accepted = reconcile_bill(&[ingest_file("accepted-export", &[accepted_row], &[accepted_row])])
        .expect("the preceding complete bill is accepted");
    let empty_files = [ingest_file("empty-export", &[], &[])];

    assert_eq!(reconcile_bill(&[]), Err(BillError::EmptyInput));
    assert_eq!(
        reconcile_bill(&empty_files),
        Err(BillError::EmptyFile { file_index: 0 }),
    );
    assert_eq!(accepted.line_count(), 1);
    assert_eq!(accepted.totals()[0].net(), Money::new(10_000_000_000, Currency::USD));

    let recovery_row = row(2, "Usage", "APICall", "0.7500000000", "USD");
    let recovered = reconcile_bill(&[ingest_file("recovery-export", &[recovery_row], &[recovery_row])])
        .expect("a fresh complete bill reconciles after empty evidence is rejected");

    assert_eq!(recovered.file_count(), 1);
    assert_eq!(recovered.line_count(), 1);
    assert_eq!(recovered.totals().len(), 1);
    assert_eq!(recovered.totals()[0].key().usage(), "APICall");
    assert_eq!(recovered.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
    assert_eq!(recovered.totals()[0].credits(), Money::new(0, Currency::USD));
    assert_eq!(recovered.totals()[0].net(), Money::new(7_500_000_000, Currency::USD));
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
    let result = reconcile_bill(&[ingest_file(
        "valid-after-missing-currency",
        &[valid_row],
        &[valid_row],
    )])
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
    #[allow(clippy::arithmetic_side_effects)]
    fn grouped_contribution_totals_conserve(
        total: &inventory_assessment::finance::bill::BillTotal<'_>,
        contributions: &[inventory_assessment::finance::bill::BillContribution<'_>],
    ) {
        let charges = contributions
            .iter()
            .map(|contribution| contribution.amount().scaled_units())
            .filter(|amount| *amount > 0)
            .sum::<i128>();
        let credits = contributions
            .iter()
            .map(|contribution| contribution.amount().scaled_units())
            .filter(|amount| *amount < 0)
            .sum::<i128>();

        assert_eq!(total.charges().scaled_units(), charges);
        assert_eq!(total.credits().scaled_units(), credits);
        assert_eq!(total.net().scaled_units(), charges + credits);
        assert!(contributions.iter().all(|contribution| {
            contribution.key() == total.key()
                && contribution.amount() == contribution.source_line().amount()
        }));
    }
    let usd_charge = row(1, "Usage", "Compute", "1.2300000000", "USD");
    let usd_credit = row(2, "Credit", "Compute", "-0.2300000000", "USD");
    let eur_charge = row(3, "Usage", "Compute", "4.5000000000", "EUR");
    let file_rows = [usd_charge, usd_credit, eur_charge];
    let files = [ingest_file("multi-currency", &file_rows, &file_rows)];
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

    for (total_index, total) in result.totals().iter().enumerate() {
        let (grouped_total, contributions) = result
            .total_contributions(total_index)
            .expect("every total retains its exact source contribution group");
        assert_eq!(grouped_total, total);
        grouped_contribution_totals_conserve(total, contributions);
    }
}

#[test]
fn charge_with_missing_credit_amount_is_rejected_at_source_verification() {
    let charge = row(1, "Usage", "Compute", "12.3000000000", "USD");
    let missing_credit = Cur2ExportRow {
        row_number: 2,
        line_item_type: Some("Credit"),
        amount: None,
        ..row(2, "Credit", "Compute", "-2.3000000000", "USD")
    };
    let source_rows = [charge, missing_credit];

    let source_digest = bill_export_content_digest(&source_rows)
        .expect("source fixture is within the export limit");
    let manifest = BillExportManifest::from_upstream("invalid-source", 2, source_digest);
    assert!(matches!(
        BillExportEvidence::verify(manifest, &source_rows),
        Err(BillError::Cur2Adapter(Cur2AdapterError::InvalidRequiredField {
            row_number: 2,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        })),
    ));
}

#[test]
fn charge_overflow_rejects_public_reconciliation_and_a_later_bill_recovers() {
    let first_row = row(
        1,
        "Usage",
        "APICall",
        "8507059173023461586584365185.7942052864",
        "USD",
    );
    let second_row = row(
        2,
        "Usage",
        "APICall",
        "8507059173023461586584365185.7942052864",
        "USD",
    );
    let first_line = adapt(&first_row);
    let second_line = adapt(&second_row);

    assert_eq!(
        first_line.amount(),
        Money::new(1_i128 << 126, Currency::USD),
    );
    assert_eq!(
        second_line.amount(),
        Money::new(1_i128 << 126, Currency::USD),
    );
    assert_eq!(first_line.resource_id(), None);
    assert_eq!(second_line.resource_id(), None);

    let overflow_rows = [first_row, second_row];
    let overflow_files = [ingest_file("overflowing-charges", &overflow_rows, &overflow_rows)];
    assert_eq!(
        reconcile_bill(&overflow_files),
        Err(BillError::Amount(PriceError::Overflow)),
    );

    let recovery_row = row(3, "Usage", "APICall", "0.7500000000", "USD");
    let recovery_files = [ingest_file("recovered-after-overflow", &[recovery_row], &[recovery_row])];
    let recovered = reconcile_bill(&recovery_files)
        .expect("a valid bill succeeds after charge overflow rejection");

    assert_eq!(recovered.file_count(), 1);
    assert_eq!(recovered.line_count(), 1);
    assert_eq!(recovered.totals().len(), 1);
    assert_eq!(recovered.totals()[0].key().usage(), "APICall");
    assert_eq!(recovered.totals()[0].key().resource_id(), None);
    assert_eq!(recovered.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
    assert_eq!(recovered.totals()[0].credits(), Money::new(0, Currency::USD));
    assert_eq!(recovered.totals()[0].net(), Money::new(7_500_000_000, Currency::USD));
}

#[test]
fn conflicting_duplicate_file_ids_reject_and_a_later_bill_recovers() {
    let accepted_row = row(1, "Usage", "Compute", "1.0000000000", "USD");
    let conflicting_row = row(2, "Usage", "Compute", "9.0000000000", "USD");
    let accepted_files = [ingest_file("reused-id", &[accepted_row], &[accepted_row])];
    let accepted = reconcile_bill(&accepted_files).expect("initial bill is valid");
    let conflicting_files = [
        ingest_file("reused-id", &[accepted_row], &[accepted_row]),
        ingest_file("reused-id", &[conflicting_row], &[conflicting_row]),
    ];
    let rejected = reconcile_bill(&conflicting_files);

    assert_eq!(accepted.line_count(), 1);
    assert_eq!(accepted.totals()[0].net(), Money::new(10_000_000_000, Currency::USD));
    assert_eq!(
        rejected,
        Err(BillError::DuplicateFileId { file_id: "reused-id" }),
    );

    let recovery_row = row(3, "Credit", "Recovery", "-0.3333333333", "EUR");
    let recovery_files = [ingest_file("recovered-id", &[recovery_row], &[recovery_row])];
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
