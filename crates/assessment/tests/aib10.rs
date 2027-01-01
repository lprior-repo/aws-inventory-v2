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

use inventory_assessment::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow};
use inventory_assessment::finance::discount_allocation::{
    AllocationScope, DeclaredCurRows, DeclaredDiscountOutcome, DiscountAllocationError,
    DiscountAllocationProvenance, DiscountQualification, ExportCompleteness, UnallocatedReason,
    allocate_declared_discounts, allocate_discount,
};
use inventory_assessment::prices::p01::Currency;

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

        bedrock_model: None,
    }
}

fn allocate(
    source_row_number: usize,
    rows: &[Cur2ExportRow<'_>],
) -> Result<
    inventory_assessment::finance::discount_allocation::DiscountAllocation,
    DiscountAllocationError,
> {
    allocate_discount(source_row_number, &DeclaredCurRows::from_rows(rows)?)
}

#[test]
fn public_consumer_allocates_discount_and_reports_only_declared_linkage() {
    let discount = cur2_row(5, "Discount", "-10.00", "USD", Some("i-source"));
    let usage = cur2_row(6, "Usage", "100.00", "USD", Some("i-source"));
    let rows = [discount, usage];

    let result = allocate(5, &rows).expect("valid declared CUR rows allocate");
    assert_eq!(result.source_row_number(), 5);
    assert_eq!(result.allocations().len(), 1);
    assert_eq!(result.allocations()[0].row_number(), 6);
    assert_eq!(
        result.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(result.allocations()[0].amount().currency(), Currency::USD);
    assert_eq!(
        1_000_000_000_000 + result.allocations()[0].amount().scaled_units(),
        900_000_000_000,
    );
    assert_eq!(result.remainder().scaled_units(), 0);
    assert_eq!(result.remainder().currency(), Currency::USD);
    assert_eq!(
        result.provenance(),
        DiscountAllocationProvenance::DeclaredCurLinkage
    );
    assert_eq!(result.scope(), AllocationScope::ProvidedRowsOnly);
    assert_eq!(result.export_completeness(), ExportCompleteness::Unknown);
    assert_eq!(
        result.qualification(),
        DiscountQualification::EligibleLinkedUsage
    );
}

#[test]
fn no_eligible_target_after_success_keeps_full_credit_visible() {
    let discount = cur2_row(10, "Discount", "-10.00", "USD", Some("i-source"));
    let linked_usage = cur2_row(11, "Usage", "100.00", "USD", Some("i-source"));
    let eligible_rows = [discount, linked_usage];
    let eligible = allocate(10, &eligible_rows).expect("eligible allocation succeeds");
    assert_eq!(
        eligible.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(
        eligible.qualification(),
        DiscountQualification::EligibleLinkedUsage
    );

    let unrelated_usage = cur2_row(12, "Usage", "10.00", "USD", Some("i-other"));
    let linked_fee = cur2_row(13, "Fee", "10.00", "USD", Some("i-source"));
    let no_target_rows = [discount, unrelated_usage, linked_fee];
    let no_target_result = allocate(10, &no_target_rows);
    assert!(matches!(
        no_target_result,
        Err(DiscountAllocationError::NoEligibleTarget { row_number: 10, remainder, .. })
            if remainder.scaled_units() == -100_000_000_000 && remainder.currency() == Currency::USD
    ));
    let provided = DeclaredCurRows::from_rows(&no_target_rows).expect("declared rows are valid");
    let outcome =
        allocate_declared_discounts(&provided).expect("consumer retains unallocated discounts");
    assert!(matches!(
        outcome.outcomes().first(),
        Some(DeclaredDiscountOutcome::Unallocated {
            source_row_number: 10,
            amount,
            reason: UnallocatedReason::NoEligibleTarget,
            scope: AllocationScope::ProvidedRowsOnly,
            export_completeness: ExportCompleteness::Unknown,
        }) if amount.scaled_units() == -100_000_000_000 && amount.currency() == Currency::USD
    ));
    let success_rows = [discount, linked_usage];
    let success_outcome = allocate_declared_discounts(
        &DeclaredCurRows::from_rows(&success_rows).expect("success rows are valid"),
    )
    .expect("consumer allocates linked discount");
    assert!(matches!(
        success_outcome.outcomes().first(),
        Some(DeclaredDiscountOutcome::Allocated(allocation))
            if allocation.allocations().first().is_some_and(|target| {
                target.row_number() == 11
                    && target.amount().scaled_units() == -100_000_000_000
            })
    ));
}

#[test]
fn consumer_recovers_after_unallocated_discount_without_repeating_stale_allocation() {
    let first_discount = cur2_row(15, "Discount", "-3.25", "USD", Some("i-first"));
    let first_usage = cur2_row(16, "Usage", "10.00", "USD", Some("i-first"));
    let unallocated_discount = cur2_row(17, "Discount", "-2.00", "USD", Some("i-missing"));
    let final_discount = cur2_row(18, "Discount", "-4.00", "USD", Some("i-final"));
    let final_usage = cur2_row(19, "Usage", "10.00", "USD", Some("i-final"));
    let rows = [
        first_discount,
        first_usage,
        unallocated_discount,
        final_discount,
        final_usage,
    ];

    let outcomes = allocate_declared_discounts(
        &DeclaredCurRows::from_rows(&rows).expect("provided rows are valid"),
    )
    .expect("consumer records each discount outcome");
    assert_eq!(outcomes.outcomes().len(), 3);
    assert!(matches!(
        outcomes.outcomes().first(),
        Some(DeclaredDiscountOutcome::Allocated(allocation))
            if allocation.source_row_number() == 15
                && allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 16
                        && target.amount().scaled_units() == -32_500_000_000
                })
                && allocation.remainder().scaled_units() == 0
    ));
    assert!(matches!(
        outcomes.outcomes().get(1),
        Some(DeclaredDiscountOutcome::Unallocated {
            source_row_number: 17,
            amount,
            reason: UnallocatedReason::NoEligibleTarget,
            scope: AllocationScope::ProvidedRowsOnly,
            export_completeness: ExportCompleteness::Unknown,
        }) if amount.scaled_units() == -20_000_000_000
            && amount.currency() == Currency::USD
    ));
    let source_total = [-32_500_000_000i128, -20_000_000_000, -40_000_000_000]
        .into_iter()
        .sum::<i128>();
    let outcome_total = outcomes
        .outcomes()
        .iter()
        .map(|outcome| match outcome {
            DeclaredDiscountOutcome::Allocated(allocation) => {
                allocation
                    .allocations()
                    .iter()
                    .map(|target| target.amount().scaled_units())
                    .sum::<i128>()
                    + allocation.remainder().scaled_units()
            }
            DeclaredDiscountOutcome::Unallocated { amount, .. } => amount.scaled_units(),
        })
        .sum::<i128>();
    assert_eq!(outcome_total, source_total);
    assert!(matches!(
        outcomes.outcomes().get(2),
        Some(DeclaredDiscountOutcome::Allocated(allocation))
            if allocation.source_row_number() == 18
                && allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 19
                        && target.amount().scaled_units() == -40_000_000_000
                })
                && allocation.remainder().scaled_units() == 0
    ));
}

#[test]
fn signed_credit_and_excess_discount_preserve_remainder_without_clamping() {
    let credit = cur2_row(20, "Credit", "2.00", "USD", Some("i-credit"));
    let usage = cur2_row(21, "Usage", "1.25", "USD", Some("i-credit"));
    let credit_rows = [credit, usage];
    let positive = allocate(20, &credit_rows).expect("valid credit allocates");
    assert_eq!(
        positive.allocations()[0].amount().scaled_units(),
        12_500_000_000
    );
    assert_eq!(positive.remainder().scaled_units(), 7_500_000_000);
    assert_eq!(
        positive.allocations()[0].amount().scaled_units() + positive.remainder().scaled_units(),
        20_000_000_000,
    );

    let excess = cur2_row(30, "Discount", "-12.00", "USD", Some("i-excess"));
    let capacity = cur2_row(31, "Usage", "10.00", "USD", Some("i-excess"));
    let excess_rows = [excess, capacity];
    let negative = allocate(30, &excess_rows).expect("excess discount remains signed");
    assert_eq!(
        negative.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(negative.remainder().scaled_units(), -20_000_000_000);
    assert_eq!(
        negative.allocations()[0].amount().scaled_units() + negative.remainder().scaled_units(),
        -120_000_000_000,
    );
}

#[test]
fn exact_capacity_discount_is_fully_allocated_with_zero_remainder() {
    let discount = cur2_row(25, "Discount", "-100.00", "USD", Some("i-exact"));
    let usage = cur2_row(26, "Usage", "100.00", "USD", Some("i-exact"));
    let result = allocate(25, &[discount, usage]).expect("exact eligible capacity allocates");

    assert_eq!(result.allocations().len(), 1);
    assert_eq!(result.allocations()[0].row_number(), 26);
    assert_eq!(
        result.allocations()[0].amount().scaled_units(),
        -1_000_000_000_000
    );
    assert_eq!(result.remainder().scaled_units(), 0);
    assert_eq!(
        1_000_000_000_000 + result.allocations()[0].amount().scaled_units(),
        0,
    );
}

#[test]
fn source_substitution_and_missing_source_are_rejected() {
    let substituted_source = cur2_row(40, "Usage", "-3.25", "USD", Some("i-source"));
    assert_eq!(
        allocate(40, &[substituted_source]),
        Err(DiscountAllocationError::InvalidSourceCategory { row_number: 40 }),
    );

    let missing_both_resource_ids = [
        cur2_row(42, "Discount", "-3.25", "USD", None),
        cur2_row(43, "Usage", "10.00", "USD", None),
    ];
    assert!(matches!(
        allocate(42, &missing_both_resource_ids),
        Err(DiscountAllocationError::NoEligibleTarget { row_number: 42, remainder, .. })
            if remainder.scaled_units() == -32_500_000_000
    ));

    let only_usage = cur2_row(41, "Usage", "10.00", "USD", Some("i-source"));
    assert_eq!(
        allocate(40, &[only_usage]),
        Err(DiscountAllocationError::MissingSourceRow { row_number: 40 }),
    );
}

#[test]
fn invalid_declared_rows_reject_and_next_valid_call_recovers() {
    let discount = cur2_row(50, "Discount", "-11.00", "USD", Some("i-source"));
    let malformed = Cur2ExportRow {
        usage_amount: Some("not-money"),
        ..cur2_row(51, "Usage", "10.00", "USD", Some("i-source"))
    };
    assert!(matches!(
        DeclaredCurRows::from_rows(&[discount, malformed]),
        Err(DiscountAllocationError::Cur2Adapter(
            Cur2AdapterError::InvalidUsageAmount { row_number: 51, .. }
        )),
    ));

    let valid_usage = cur2_row(52, "Usage", "10.00", "USD", Some("i-source"));
    let valid_rows = [discount, valid_usage];
    let recovered = allocate(50, &valid_rows).expect("valid call after rejection succeeds");
    assert_eq!(recovered.allocations().len(), 1);
    assert_eq!(
        recovered.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(recovered.remainder().scaled_units(), -10_000_000_000);
    assert_eq!(
        recovered.qualification(),
        DiscountQualification::EligibleLinkedUsage
    );
}

#[test]
fn independent_linkage_substitutions_and_missing_resource_ids_do_not_match() {
    let source = cur2_row(70, "Discount", "-3.25", "USD", Some("i-source"));
    let linked = cur2_row(71, "Usage", "10.00", "USD", Some("i-source"));
    let substituted = [
        Cur2ExportRow {
            payer_account: Some("999999999999"),
            ..linked
        },
        Cur2ExportRow {
            usage_account: Some("999999999999"),
            ..linked
        },
        Cur2ExportRow {
            region: Some("eu-west-1"),
            ..linked
        },
        Cur2ExportRow {
            service: Some("AmazonS3"),
            ..linked
        },
        Cur2ExportRow {
            usage: Some("USE1-BoxUsage:m6.large"),
            ..linked
        },
        Cur2ExportRow {
            bill_billing_period_start_date: Some("2026-11-01T00:00:00Z"),
            ..linked
        },
        Cur2ExportRow {
            resource_id: Some("i-other"),
            ..linked
        },
    ];
    for usage in substituted {
        assert_no_linked_target(source, usage);
    }
    assert_no_linked_target(
        source,
        Cur2ExportRow {
            resource_id: None,
            ..linked
        },
    );
    assert_no_linked_target(
        Cur2ExportRow {
            resource_id: None,
            ..source
        },
        linked,
    );
    assert_no_linked_target(
        Cur2ExportRow {
            resource_id: None,
            ..source
        },
        Cur2ExportRow {
            resource_id: None,
            ..linked
        },
    );
}

#[test]
fn different_usage_intervals_do_not_receive_linked_discount() {
    let source = Cur2ExportRow {
        usage_start: Some("2026-10-03T01:00:00Z"),
        usage_end: Some("2026-10-03T02:00:00Z"),
        ..cur2_row(72, "Discount", "-10.00", "USD", Some("i-source"))
    };
    let earlier_usage = cur2_row(73, "Usage", "100.00", "USD", Some("i-source"));
    let later_usage = Cur2ExportRow {
        usage_start: Some("2026-10-03T01:00:00Z"),
        usage_end: Some("2026-10-03T02:00:00Z"),
        ..cur2_row(74, "Usage", "100.00", "USD", Some("i-source"))
    };
    let rows = [source, earlier_usage, later_usage];

    let result = allocate(72, &rows).expect("matching later usage receives discount");
    assert_eq!(result.allocations().len(), 1);
    assert_eq!(result.allocations()[0].row_number(), 74);
    assert_eq!(
        result.allocations()[0].amount().scaled_units(),
        -100_000_000_000
    );
    assert_eq!(result.remainder().scaled_units(), 0);

    let zero_denominator = Cur2ExportRow {
        usage_amount: Some("0"),
        ..later_usage
    };
    let rows_without_usable_denominator = [source, earlier_usage, zero_denominator];
    assert!(matches!(
        allocate(72, &rows_without_usable_denominator),
        Err(DiscountAllocationError::NoEligibleTarget { row_number: 72, remainder, .. })
            if remainder.scaled_units() == -100_000_000_000
                && remainder.currency() == Currency::USD
    ));

    let negative_denominator = Cur2ExportRow {
        usage_amount: Some("-1"),
        ..later_usage
    };
    let rows_with_negative_denominator = [source, earlier_usage, negative_denominator];
    assert!(matches!(
        allocate(72, &rows_with_negative_denominator),
        Err(DiscountAllocationError::NoEligibleTarget { row_number: 72, remainder, .. })
            if remainder.scaled_units() == -100_000_000_000
                && remainder.currency() == Currency::USD
    ));

    let positive_denominator = Cur2ExportRow {
        usage_amount: Some("1"),
        ..later_usage
    };
    let recovery_rows = [source, earlier_usage, positive_denominator];
    let recovered =
        allocate(72, &recovery_rows).expect("positive denominator restores valid match");
    assert_eq!(recovered.allocations().len(), 1);
    assert_eq!(recovered.allocations()[0].row_number(), 74);
    assert_eq!(recovered.remainder().scaled_units(), 0);
}

fn assert_no_linked_target(source: Cur2ExportRow<'_>, usage: Cur2ExportRow<'_>) {
    let rows = [source, usage];
    assert!(matches!(
        allocate(source.row_number, &rows),
        Err(DiscountAllocationError::NoEligibleTarget { row_number, remainder, .. })
            if row_number == source.row_number
                && remainder.scaled_units() == -32_500_000_000
                && remainder.currency() == Currency::USD
    ));
}

#[test]
fn duplicate_rows_and_linked_currency_mismatch_reject_atomically() {
    let discount = cur2_row(60, "Discount", "-15.00", "USD", Some("i-source"));
    let usage = cur2_row(61, "Usage", "10.00", "USD", Some("i-source"));
    assert_eq!(
        DeclaredCurRows::from_rows(&[discount, usage, usage]),
        Err(DiscountAllocationError::DuplicateRowNumber { row_number: 61 }),
    );

    let eur_usage = cur2_row(62, "Usage", "10.00", "EUR", Some("i-source"));
    assert_eq!(
        allocate(60, &[discount, usage, eur_usage]),
        Err(DiscountAllocationError::CurrencyMismatch { row_number: 62 }),
    );

    let first_discount = cur2_row(63, "Discount", "-2.00", "USD", Some("i-first"));
    let first_usage = cur2_row(64, "Usage", "10.00", "USD", Some("i-first"));
    let later_discount = cur2_row(65, "Discount", "-3.00", "USD", Some("i-second"));
    let later_eur_usage = cur2_row(66, "Usage", "10.00", "EUR", Some("i-second"));
    let mixed_rows = [first_discount, first_usage, later_discount, later_eur_usage];
    let mixed = DeclaredCurRows::from_rows(&mixed_rows).expect("row set is structurally valid");
    assert_eq!(
        allocate_declared_discounts(&mixed),
        Err(DiscountAllocationError::CurrencyMismatch { row_number: 66 }),
        "fatal consumer errors reject the whole batch without exposing a partial sum",
    );

    let recovery_discount = cur2_row(67, "Discount", "-4.00", "USD", Some("i-recovery"));
    let recovery_usage = cur2_row(68, "Usage", "10.00", "USD", Some("i-recovery"));
    let recovery_rows = [recovery_discount, recovery_usage];
    let recovery = DeclaredCurRows::from_rows(&recovery_rows).expect("recovery rows are valid");
    let recovered = allocate_declared_discounts(&recovery).expect("valid later batch recovers");
    assert!(matches!(
        recovered.outcomes().first(),
        Some(DeclaredDiscountOutcome::Allocated(allocation))
            if allocation.source_row_number() == 67
                && allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 68
                        && target.amount().scaled_units() == -40_000_000_000
                })
                && allocation.remainder().scaled_units() == 0
    ));
}

#[test]
fn declared_discount_allocation_scales_to_the_cur_row_limit()
-> Result<(), Box<dyn std::error::Error>> {
    const PAIRS: usize = 50_000;
    let bound = std::time::Duration::from_secs(20);
    let resource_ids: Vec<String> = (0..PAIRS).map(|index| format!("i-{index:08}")).collect();
    let usage = (1..=PAIRS)
        .zip(&resource_ids)
        .map(|(row, resource_id)| cur2_row(row, "Usage", "10.00", "USD", Some(resource_id)));
    let discounts = (50_001..=100_000)
        .zip(&resource_ids)
        .map(|(row, resource_id)| cur2_row(row, "Discount", "-1.00", "USD", Some(resource_id)));
    let rows: Vec<Cur2ExportRow<'_>> = usage.chain(discounts).collect();
    let declared = DeclaredCurRows::from_rows(&rows)?;
    let started = std::time::Instant::now();
    let outcome = allocate_declared_discounts(&declared)?;
    let elapsed = started.elapsed();
    eprintln!(
        "allocate_declared_discounts over {} rows took {elapsed:?}",
        rows.len()
    );
    if outcome.outcomes().len() != PAIRS
        || !outcome.outcomes().iter().all(|item_outcome| {
            matches!(
                item_outcome,
                DeclaredDiscountOutcome::Allocated(allocation)
                    if allocation.allocations().len() == 1
                        && allocation.remainder().scaled_units() == 0
            )
        })
    {
        return Err("every discount must allocate fully to its own usage row".into());
    }
    if elapsed >= bound {
        return Err(format!("allocation took {elapsed:?}").into());
    }
    let next_started = std::time::Instant::now();
    for source in 50_001..=100_000 {
        allocate_discount(source, &declared)?;
    }
    let next_elapsed = next_started.elapsed();
    eprintln!("{PAIRS} allocate_discount calls took {next_elapsed:?}");
    if next_elapsed >= bound {
        return Err(format!("single allocations took {next_elapsed:?}").into());
    }
    Ok(())
}
