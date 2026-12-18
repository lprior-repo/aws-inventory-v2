use inventory_assessment::finance::charge_category::{ChargeCategory, classify_cur_line};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportManifest, Cur2ExportRow, Cur2Line, ValidatedCur2Export,
    adapt_cur2_row,
};
use inventory_assessment::finance::discount_allocation::{
    CompleteCurEvidence, DiscountAllocationError, PartialDiscountAllocation, PartialUsageEvidence,
    allocate_discount, allocate_discount_complete,
};
use inventory_assessment::prices::p01::Currency;
use sha2::{Digest, Sha256};

fn cur2_row<'a>(
    row_number: usize,
    line_item_type: &'a str,
    amount: &'a str,
    currency: &'a str,
    resource_id: Option<&'a str>,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("USE1-BoxUsage:m7i.large"),
        usage_start: Some("2026-10-03T00:00:00Z"),
        usage_end: Some("2026-10-03T01:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some(currency),
        resource_id,
    }
}

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 allocation fixture")
}

fn export_manifest<'source>(
    identity: &'source str,
    authoritative_rows: &[Cur2ExportRow<'_>],
) -> Cur2ExportManifest<'source> {
    let mut digest = Sha256::new();
    digest.update(b"inventory-assessment-cur2-export-v1");
    update_manifest_text(&mut digest, Some(identity));
    digest.update((authoritative_rows.len() as u128).to_be_bytes());
    for row in authoritative_rows {
        digest.update((row.row_number as u128).to_be_bytes());
        update_manifest_text(&mut digest, row.line_item_type);
        update_manifest_text(&mut digest, row.reservation_arn);
        update_manifest_text(&mut digest, row.bill_billing_period_start_date);
        update_manifest_text(&mut digest, row.payer_account);
        update_manifest_text(&mut digest, row.usage_account);
        update_manifest_text(&mut digest, row.region);
        update_manifest_text(&mut digest, row.service);
        update_manifest_text(&mut digest, row.usage);
        update_manifest_text(&mut digest, row.usage_start);
        update_manifest_text(&mut digest, row.usage_end);
        update_manifest_text(&mut digest, row.usage_amount);
        update_manifest_text(&mut digest, row.amount);
        update_manifest_text(&mut digest, row.currency);
        update_manifest_text(&mut digest, row.resource_id);
    }
    Cur2ExportManifest::new(identity, authoritative_rows.len(), digest.finalize().into())
        .expect("independent fixture manifest is valid")
}

fn update_manifest_text(digest: &mut Sha256, value: Option<&str>) {
    match value {
        Some(value) => {
            digest.update([1]);
            digest.update((value.len() as u128).to_be_bytes());
            digest.update(value.as_bytes());
        }
        None => digest.update([0]),
    }
}

fn validated_export<'source, 'data>(
    manifest: Cur2ExportManifest<'source>,
    rows: &'source [Cur2ExportRow<'data>],
) -> ValidatedCur2Export<'source, 'data> {
    inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(manifest, rows)
        .expect("complete CUR2 export rows validate")
}

fn allocate_partial(
    discount: &Cur2Line<'_>,
    rows: &[Cur2ExportRow<'_>],
) -> DiscountAllocationError {
    let evidence = PartialUsageEvidence::from_rows(rows).expect("valid test CUR2 rows");
    allocate_discount(discount, evidence).expect_err("unverified rows must not report success")
}

fn assert_partial(
    result: &PartialDiscountAllocation,
    source_row_number: usize,
    allocation_row_number: usize,
    allocation_units: i128,
    remainder_units: i128,
) {
    assert_eq!(result.source_row_number(), source_row_number);
    assert_eq!(result.observed_allocations().len(), 1);
    assert_eq!(
        result.observed_allocations()[0].row_number(),
        allocation_row_number
    );
    assert_eq!(
        result.observed_allocations()[0].amount().scaled_units(),
        allocation_units
    );
    assert_eq!(
        result.observed_allocations()[0].amount().currency(),
        Currency::USD
    );
    assert_eq!(result.observed_remainder().scaled_units(), remainder_units);
    assert_eq!(result.observed_remainder().currency(), Currency::USD);
}

#[test]
fn complete_public_consumer_binds_manifest_to_source_rows_and_preserves_identity() {
    let invalid_identity = Cur2ExportManifest::new("\n", 0, [0; 32]);
    assert_eq!(
        invalid_identity,
        Err(Cur2AdapterError::InvalidManifestIdentity)
    );

    let discount_row = cur2_row(5, "Discount", "-3.25", "USD", Some("i-source"));
    let linked_usage = cur2_row(6, "Usage", "10.00", "USD", Some("i-source"));
    let discount = adapt(&discount_row);
    let complete_rows = [discount_row, linked_usage];
    let complete_submission = [discount_row, linked_usage];
    let complete_manifest = export_manifest("cur2://2026-10/complete", &complete_rows);
    let evidence = CompleteCurEvidence::from_complete_export(validated_export(
        complete_manifest,
        &complete_submission,
    ));
    assert_eq!(evidence.manifest().identity(), "cur2://2026-10/complete");
    assert_eq!(
        evidence.manifest().expected_row_count(),
        complete_rows.len()
    );
    assert_eq!(
        evidence.manifest().content_digest(),
        complete_manifest.content_digest(),
    );
    let allocation =
        allocate_discount_complete(&discount, evidence).expect("complete linked usage allocates");
    assert_eq!(allocation.source_row_number(), 5);
    assert_eq!(allocation.allocations().len(), 1);
    assert_eq!(allocation.allocations()[0].row_number(), 6);
    assert_eq!(
        allocation.allocations()[0].amount().scaled_units(),
        -32_500_000_000
    );
    assert_eq!(allocation.unallocated_remainder().scaled_units(), 0);

    let unrelated_usage = cur2_row(7, "Usage", "10.00", "USD", Some("i-other"));
    let no_target_rows = [discount_row, unrelated_usage];
    let no_target_submission = [discount_row, unrelated_usage];
    let no_target_manifest = export_manifest("cur2://2026-10/no-target", &no_target_rows);
    let no_target_validated = validated_export(no_target_manifest, &no_target_submission);
    let no_target_evidence = CompleteCurEvidence::from_complete_export(no_target_validated);
    match allocate_discount_complete(&discount, no_target_evidence) {
        Err(DiscountAllocationError::NoEligibleTarget(allocation)) => {
            assert!(allocation.allocations().is_empty());
            assert_eq!(
                allocation.unallocated_remainder().scaled_units(),
                -32_500_000_000
            );
            assert_eq!(allocation.unallocated_remainder().currency(), Currency::USD);
        }
        Err(error) => panic!("expected visible unallocated discount, got {error}"),
        Ok(_) => panic!("a no-target export cannot publish successful allocation"),
    }

    let limited_first = cur2_row(6, "Usage", "2.00", "USD", Some("i-source"));
    let omitted_usage = cur2_row(7, "Usage", "10.00", "USD", Some("i-source"));
    let authoritative_rows = [discount_row, limited_first, omitted_usage];
    let authoritative_manifest =
        export_manifest("cur2://2026-10/authoritative", &authoritative_rows);

    assert_eq!(
        inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(
            authoritative_manifest,
            &[discount_row, limited_first],
        ),
        Err(Cur2AdapterError::ManifestRowCountMismatch {
            expected: authoritative_rows.len(),
            actual: 2,
        }),
    );
    let substituted_usage = cur2_row(7, "Usage", "11.00", "USD", Some("i-source"));
    let substituted_rows = [discount_row, limited_first, substituted_usage];
    assert_eq!(
        inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(
            authoritative_manifest,
            &substituted_rows,
        ),
        Err(Cur2AdapterError::ManifestContentMismatch),
    );
    let wrong_identity_manifest = Cur2ExportManifest::new(
        "cur2://2026-10/substituted-identity",
        authoritative_rows.len(),
        authoritative_manifest.content_digest(),
    )
    .expect("manifest identity is valid");
    assert_eq!(
        inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(
            wrong_identity_manifest,
            &authoritative_rows,
        ),
        Err(Cur2AdapterError::ManifestContentMismatch),
    );
    let authoritative = inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(
        authoritative_manifest,
        &authoritative_rows,
    )
    .expect("independently committed export rows validate");
    assert_eq!(
        authoritative.manifest().expected_row_count(),
        authoritative_rows.len()
    );
    let duplicate_usage = cur2_row(5, "Usage", "10.00", "USD", Some("i-source"));
    let duplicate_rows = [discount_row, duplicate_usage];
    let duplicate_manifest = export_manifest("cur2://2026-10/duplicate-row", &duplicate_rows);
    assert_eq!(
        inventory_assessment::finance::cur2_adapter::ingest_complete_cur2_export(
            duplicate_manifest,
            &duplicate_rows,
        ),
        Err(Cur2AdapterError::DuplicateRowNumber { row_number: 5 }),
    );
    let allocation = allocate_discount_complete(
        &discount,
        CompleteCurEvidence::from_complete_export(authoritative),
    )
    .expect("complete linked usage allocates against the entire validated export");
    assert_eq!(allocation.allocations().len(), 2);
    assert_eq!(allocation.allocations()[0].row_number(), 6);
    assert_eq!(allocation.allocations()[1].row_number(), 7);
    assert_eq!(
        allocation.allocations()[0].amount().scaled_units(),
        -20_000_000_000
    );
    assert_eq!(
        allocation.allocations()[1].amount().scaled_units(),
        -12_500_000_000
    );
    assert_eq!(allocation.unallocated_remainder().scaled_units(), 0);

    let excess_discount_row = cur2_row(8, "Discount", "-15.00", "USD", Some("i-excess"));
    let limited_usage = cur2_row(9, "Usage", "10.00", "USD", Some("i-excess"));
    let excess_discount = adapt(&excess_discount_row);
    let excess_rows = [excess_discount_row, limited_usage];
    let excess_submission = [excess_discount_row, limited_usage];
    let excess_manifest = export_manifest("cur2://2026-10/excess", &excess_rows);
    let excess_validated = validated_export(excess_manifest, &excess_submission);
    let excess_evidence = CompleteCurEvidence::from_complete_export(excess_validated);
    let excess = allocate_discount_complete(&excess_discount, excess_evidence)
        .expect("eligible linked usage accepts a signed remainder");
    assert_eq!(excess.allocations().len(), 1);
    assert_eq!(excess.allocations()[0].row_number(), 9);
    assert_eq!(
        excess.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(
        excess.unallocated_remainder().scaled_units(),
        -50_000_000_000
    );
    assert_eq!(
        excess.allocations()[0].amount().scaled_units()
            + excess.unallocated_remainder().scaled_units(),
        excess_discount.amount().scaled_units(),
    );
    let partial_error = allocate_partial(&discount, &complete_rows);
    let DiscountAllocationError::PartialEvidence(partial) = partial_error else {
        panic!("partial evidence must not report complete allocation");
    };
    assert_partial(&partial, 5, 6, -32_500_000_000, 0);
}

#[test]
fn linked_discount_from_caller_rows_remains_partial() {
    let discount_row = cur2_row(10, "Discount", "-3.25", "USD", Some("i-source"));
    let usage_row = cur2_row(11, "Usage", "10.00", "USD", Some("i-source"));
    let source_rows = [discount_row, usage_row];
    let discount = adapt(&discount_row);
    let usage = adapt(&usage_row);

    assert_eq!(
        classify_cur_line(&discount).category(),
        ChargeCategory::Discount
    );
    assert_eq!(classify_cur_line(&usage).category(), ChargeCategory::Usage);

    let error = allocate_partial(&discount, &source_rows);
    let DiscountAllocationError::PartialEvidence(allocation) = error else {
        panic!("caller-supplied rows cannot establish complete-source provenance");
    };
    assert_partial(&allocation, 10, 11, -32_500_000_000, 0);
    assert_eq!(source_rows, [discount_row, usage_row]);
}

#[test]
fn caller_rows_stay_partial_without_trusted_ingestion_evidence() {
    let discount_row = cur2_row(20, "Discount", "-3.25", "USD", Some("i-source"));
    let fabricated_usage = cur2_row(21, "Usage", "10.00", "USD", Some("i-source"));
    let discount = adapt(&discount_row);

    let fabricated_rows = [discount_row, fabricated_usage];
    let fabricated = allocate_partial(&discount, &fabricated_rows);
    let DiscountAllocationError::PartialEvidence(fabricated) = fabricated else {
        panic!("fabricated row values cannot provide trusted ingestion evidence");
    };
    assert_partial(&fabricated, 20, 21, -32_500_000_000, 0);

    let mismatched_usage = cur2_row(22, "Usage", "10.00", "USD", Some("i-other"));
    let mismatched_rows = [discount_row, mismatched_usage];
    let mismatched = allocate_partial(&discount, &mismatched_rows);
    let DiscountAllocationError::PartialEvidence(mismatched) = mismatched else {
        panic!("mismatched rows cannot provide trusted ingestion evidence");
    };
    assert!(mismatched.observed_allocations().is_empty());
    assert_eq!(
        mismatched.observed_remainder().scaled_units(),
        -32_500_000_000
    );
    assert_eq!(mismatched.observed_remainder().currency(), Currency::USD);
}

#[test]
fn missing_source_after_candidate_allocation_does_not_reuse_success() {
    let discount_row = cur2_row(30, "Discount", "-3.25", "USD", Some("i-source"));
    let usage_row = cur2_row(31, "Usage", "10.00", "USD", Some("i-source"));
    let unrelated_usage = cur2_row(32, "Usage", "10.00", "USD", Some("i-other"));
    let discount = adapt(&discount_row);

    let first = allocate_partial(&discount, &[discount_row, usage_row]);
    let DiscountAllocationError::PartialEvidence(first) = first else {
        panic!("unverified first input must remain partial");
    };
    assert_partial(&first, 30, 31, -32_500_000_000, 0);

    let adverse = allocate_partial(&discount, &[discount_row, unrelated_usage]);
    let DiscountAllocationError::PartialEvidence(adverse) = adverse else {
        panic!("unverified adverse input must remain partial");
    };
    assert!(adverse.observed_allocations().is_empty());
    assert_eq!(adverse.observed_remainder().scaled_units(), -32_500_000_000);
    assert_eq!(adverse.observed_remainder().currency(), Currency::USD);
}

#[test]
fn no_eligible_target_keeps_the_discount_visible_after_a_candidate_result() {
    let discount_row = cur2_row(40, "Discount", "-3.25", "USD", Some("i-source"));
    let linked_usage = cur2_row(41, "Usage", "10.00", "USD", Some("i-source"));
    let discount = adapt(&discount_row);
    let candidate = allocate_partial(&discount, &[discount_row, linked_usage]);
    let DiscountAllocationError::PartialEvidence(candidate) = candidate else {
        panic!("unverified candidate must remain partial");
    };
    assert_partial(&candidate, 40, 41, -32_500_000_000, 0);

    let unrelated_usage = cur2_row(42, "Usage", "10.00", "USD", Some("i-other"));
    let linked_fee = cur2_row(43, "Fee", "10.00", "USD", Some("i-source"));
    let adverse = allocate_partial(&discount, &[discount_row, unrelated_usage, linked_fee]);
    let DiscountAllocationError::PartialEvidence(adverse) = adverse else {
        panic!("unverified no-target input must remain partial");
    };
    assert!(adverse.observed_allocations().is_empty());
    assert_eq!(adverse.observed_remainder().scaled_units(), -32_500_000_000);
    assert_eq!(adverse.observed_remainder().currency(), Currency::USD);
}

#[test]
fn excess_discount_preserves_signed_remainder_without_complete_evidence() {
    let discount_row = cur2_row(50, "Discount", "-15.00", "USD", Some("i-source"));
    let usage_row = cur2_row(51, "Usage", "10.00", "USD", Some("i-source"));
    let discount = adapt(&discount_row);
    let error = allocate_partial(&discount, &[discount_row, usage_row]);
    let DiscountAllocationError::PartialEvidence(result) = error else {
        panic!("unverified linked rows must remain partial");
    };
    assert_partial(&result, 50, 51, -100_000_000_000, -50_000_000_000);
    assert_eq!(
        result.observed_allocations()[0].amount().scaled_units()
            + result.observed_remainder().scaled_units(),
        discount.amount().scaled_units(),
    );
}

#[test]
fn linked_currency_mismatch_is_rejected_without_publishing_partial_result() {
    let discount_row = cur2_row(60, "Discount", "-15.00", "USD", Some("i-source"));
    let usd_usage = cur2_row(61, "Usage", "10.00", "USD", Some("i-source"));
    let eur_usage = cur2_row(62, "Usage", "10.00", "EUR", Some("i-source"));
    let discount = adapt(&discount_row);

    for rows in [
        [discount_row, usd_usage, eur_usage],
        [eur_usage, usd_usage, discount_row],
    ] {
        assert_eq!(
            allocate_partial(&discount, &rows),
            DiscountAllocationError::CurrencyMismatch { row_number: 62 },
        );
    }
}

#[test]
fn duplicate_row_numbers_cannot_spend_usage_capacity_twice() {
    let discount_row = cur2_row(70, "Discount", "-15.00", "USD", Some("i-source"));
    let usage_row = cur2_row(71, "Usage", "10.00", "USD", Some("i-source"));
    let discount = adapt(&discount_row);
    let duplicate_rows = [discount_row, usage_row, usage_row];

    assert_eq!(
        allocate_partial(&discount, &duplicate_rows),
        DiscountAllocationError::DuplicateRowNumber { row_number: 71 },
    );
}
