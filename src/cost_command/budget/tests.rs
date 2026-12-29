use super::*;
use proptest::prelude::*;

fn sample_usage_row(row_number: usize, cost_rounded: bool) -> OwnedRow {
    OwnedRow {
        row_number,
        cost_rounded,
        line_item_type: Some("Usage".to_owned()),
        reservation_arn: None,
        period_start: Some("2026-01-01T00:00:00Z".to_owned()),
        payer_account: Some("123456789012".to_owned()),
        usage_account: Some("111111111111".to_owned()),
        region: Some("us-east-1".to_owned()),
        service: Some("AmazonEC2".to_owned()),
        usage: Some("BoxUsage:m7i.large".to_owned()),
        usage_start: Some("2026-01-05T12:00:00Z".to_owned()),
        usage_end: Some("2026-01-05T13:00:00Z".to_owned()),
        usage_amount: Some("1".to_owned()),
        amount: Some("2.5".to_owned()),
        currency: Some("USD".to_owned()),
        resource_id: Some("i-0123456789abcdef0".to_owned()),
    }
}

#[test]
fn budget_defaults_and_limits_track_remaining_and_numbering() {
    let default_budget = ExportBudget::default();
    assert_eq!(default_budget, ExportBudget::new());
    assert_eq!(default_budget.rows_read(), 0);
    assert_eq!(default_budget.max_rows(), MAX_BILL_LINES);
    assert_eq!(default_budget.remaining(), MAX_BILL_LINES);

    let mut budget = ExportBudget::with_limit(2);
    assert_eq!(budget.admit_row("part-1.parquet"), Ok(1));
    assert_eq!(budget.rows_read(), 1);
    assert_eq!(budget.remaining(), 1);
    assert_eq!(budget.admit_row("part-2.parquet"), Ok(2));
    assert_eq!(budget.rows_read(), 2);
    assert_eq!(budget.remaining(), 0);

    let refused = budget.admit_row("part-2.parquet");
    assert_eq!(
        refused,
        Err(Refusal {
            reason: Reason::TooManyRows,
            detail: "part-2.parquet holds row 3 of the export; at most 2 are read, and the command refuses rather than truncate".to_owned(),
        })
    );
    assert_eq!(budget.rows_read(), 2);
    assert_eq!(budget.remaining(), 0);

    let mut zero = ExportBudget::with_limit(0);
    assert_eq!(
        zero.admit_row("part-0.parquet").map_err(|r| r.reason),
        Err(Reason::TooManyRows)
    );
    assert_eq!(zero.rows_read(), 0);
}

#[test]
fn budget_handles_max_bounds_without_overflow() {
    let mut at_max = ExportBudget::from_count_with_limit(usize::MAX, usize::MAX);
    assert_eq!(at_max.remaining(), 0);
    assert_eq!(
        at_max.admit_row("overflow.parquet").map_err(|r| r.reason),
        Err(Reason::TooManyRows)
    );
    assert_eq!(at_max.rows_read(), usize::MAX);

    let mut at_bill_limit = ExportBudget::from_count(MAX_BILL_LINES);
    assert_eq!(at_bill_limit.remaining(), 0);
    assert_eq!(
        at_bill_limit
            .admit_row("limit.parquet")
            .map_err(|r| r.reason),
        Err(Reason::TooManyRows)
    );
    assert_eq!(at_bill_limit.rows_read(), MAX_BILL_LINES);
}

#[test]
fn export_assembly_tracks_global_row_numbers_and_rounded_rows() {
    let plan = ManifestPlan {
        parts: vec![
            "data/BILLING_PERIOD=2026-01/part-1.parquet".to_owned(),
            "data/BILLING_PERIOD=2026-01/part-2.parquet".to_owned(),
            "data/BILLING_PERIOD=2026-01/part-3.parquet".to_owned(),
        ],
        row_count: 3,
    };
    let mut assembly = ExportAssembly::from_plan(&plan);
    let r1 = assembly.budget_mut().admit_row("part-1.parquet");
    let r2 = assembly.budget_mut().admit_row("part-1.parquet");
    assert_eq!(r1, Ok(1));
    assert_eq!(r2, Ok(2));
    assembly.push_part(
        "data/BILLING_PERIOD=2026-01/part-1.parquet".to_owned(),
        vec![sample_usage_row(1, false), sample_usage_row(2, true)],
    );
    assembly.push_part(
        "data/BILLING_PERIOD=2026-01/part-2.parquet".to_owned(),
        Vec::new(),
    );
    let r3 = assembly.budget_mut().admit_row("part-3.parquet");
    assert_eq!(r3, Ok(3));
    assembly.push_part(
        "data/BILLING_PERIOD=2026-01/part-3.parquet".to_owned(),
        vec![sample_usage_row(3, true)],
    );
    assert_eq!(assembly.budget().rows_read(), 3);

    let export = assembly.finish();
    assert_eq!(export.parts.len(), 3);
    assert_eq!(export.row_count(), 3);
    assert_eq!(export.claimed_rows, 3);
    assert_eq!(export.rounded_rows(), BTreeSet::from([2, 3]));
}

#[test]
fn part_refusal_helpers_map_reasons_and_details() {
    assert_eq!(
        part_open_refusal("a.parquet", ErrorKind::NotFound, "no such file"),
        Refusal {
            reason: Reason::PartMissing,
            detail: "a.parquet is listed in the manifest but missing".to_owned(),
        }
    );
    assert_eq!(
        part_open_refusal(
            "a.parquet",
            ErrorKind::PermissionDenied,
            "permission denied"
        ),
        Refusal {
            reason: Reason::UnreadablePart,
            detail: "a.parquet: permission denied".to_owned(),
        }
    );
    assert_eq!(
        unreadable_part_panic("a.parquet"),
        Refusal {
            reason: Reason::UnreadablePart,
            detail: "a.parquet: the Parquet reader rejected the file".to_owned(),
        }
    );
    assert_eq!(
        scope_part_refusal(
            "a.parquet",
            refuse(Reason::MissingColumn, "required column x is absent"),
        ),
        Refusal {
            reason: Reason::MissingColumn,
            detail: "a.parquet: required column x is absent".to_owned(),
        }
    );
}

#[test]
fn bill_exports_skips_empty_parts_and_with_ledger_reconciles() {
    let export = Export {
        parts: vec![
            Part {
                file_id: "data/BILLING_PERIOD=2026-01/a.parquet".to_owned(),
                rows: vec![sample_usage_row(1, false)],
            },
            Part {
                file_id: "data/BILLING_PERIOD=2026-01/empty.parquet".to_owned(),
                rows: Vec::new(),
            },
            Part {
                file_id: "data/BILLING_PERIOD=2026-01/b.parquet".to_owned(),
                rows: vec![sample_usage_row(2, true)],
            },
        ],
        claimed_rows: 2,
    };
    let views = part_views(&export);
    assert_eq!(views.len(), 3);
    let exports = bill_exports(&export.parts, &views);
    assert_eq!(exports.len(), 2);

    let line_count = with_ledger(&export, |ledger| {
        Ok(ledger.reconciliation.contributions().len())
    });
    assert_eq!(line_count, Ok(2));

    let mismatched = Export {
        claimed_rows: 3,
        ..export.clone()
    };
    assert_eq!(
        with_ledger(&mismatched, |_| Ok(())).map_err(|r| r.reason),
        Err(Reason::RowCountMismatch)
    );

    let empty = Export {
        parts: vec![Part {
            file_id: "data/BILLING_PERIOD=2026-01/empty.parquet".to_owned(),
            rows: Vec::new(),
        }],
        claimed_rows: 0,
    };
    assert_eq!(
        with_ledger(&empty, |_| Ok(())).map_err(|r| r.reason),
        Err(Reason::EmptyPeriod)
    );
}

#[test]
fn key_lookup_batches_splits_and_clamps_zero_limit() {
    let empty: Vec<CandidateKey> = Vec::new();
    assert_eq!(key_lookup_batches(&empty, 10).count(), 0);

    let keys: Vec<CandidateKey> = vec![
        (
            "111111111111".to_owned(),
            "us-east-1".to_owned(),
            "i-1".to_owned(),
        ),
        (
            "111111111111".to_owned(),
            "us-east-1".to_owned(),
            "i-2".to_owned(),
        ),
        (
            "222222222222".to_owned(),
            "eu-west-1".to_owned(),
            "i-3".to_owned(),
        ),
    ];
    let batches: Vec<_> = key_lookup_batches(&keys, 2).collect();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches.first().map(Vec::len), Some(2));
    assert_eq!(batches.get(1).map(Vec::len), Some(1));

    let zero_limit_batches: Vec<_> = key_lookup_batches(&keys, 0).collect();
    assert_eq!(zero_limit_batches.len(), 3);
    assert!(zero_limit_batches.iter().all(|batch| batch.len() == 1));
}

proptest! {
    #[test]
    fn budget_enforces_limit_and_monotonic_global_row_numbers_across_parts(
        limit in 0usize..=64,
        part_sizes in proptest::collection::vec(0usize..=16, 0..8),
    ) {
        let total = part_sizes
            .iter()
            .fold(0usize, |acc, size| acc.saturating_add(*size));
        let mut assembly = ExportAssembly::with_budget(
            part_sizes.len(),
            total,
            ExportBudget::with_limit(limit),
        );
        let mut numbers = Vec::new();
        let mut refused = false;
        for (part_index, size) in part_sizes.iter().copied().enumerate() {
            let file_id = format!("data/part-{part_index}.parquet");
            let mut rows = Vec::new();
            for _ in 0..size {
                match assembly.budget_mut().admit_row(&file_id) {
                    Ok(number) => {
                        numbers.push(number);
                        rows.push(sample_usage_row(number, false));
                    }
                    Err(refusal) => {
                        prop_assert_eq!(refusal.reason, Reason::TooManyRows);
                        prop_assert_eq!(assembly.budget().rows_read(), limit);
                        prop_assert_eq!(assembly.budget().remaining(), 0);
                        refused = true;
                        break;
                    }
                }
            }
            if refused {
                break;
            }
            assembly.push_part(file_id, rows);
        }
        let expected_admitted = total.min(limit);
        let expected_numbers: Vec<usize> = (1..=expected_admitted).collect();
        prop_assert_eq!(numbers, expected_numbers);
        prop_assert_eq!(refused, total > limit);
        if !refused {
            prop_assert_eq!(assembly.budget().rows_read(), total);
            prop_assert_eq!(assembly.budget().remaining(), limit.saturating_sub(total));
            let export = assembly.finish();
            prop_assert_eq!(export.row_count(), total);
            prop_assert_eq!(export.parts.len(), part_sizes.len());
        }
    }

    #[test]
    fn export_rounded_rows_matches_exact_global_row_flags(
        part_flags in proptest::collection::vec(proptest::collection::vec(any::<bool>(), 0..10), 0..6),
    ) {
        let mut budget = ExportBudget::new();
        let mut parts = Vec::with_capacity(part_flags.len());
        let mut expected_rounded = BTreeSet::new();
        for (part_index, flags) in part_flags.iter().enumerate() {
            let file_id = format!("data/part-{part_index}.parquet");
            let mut rows = Vec::with_capacity(flags.len());
            for rounded in flags.iter().copied() {
                let number = budget
                    .admit_row(&file_id)
                    .map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
                if rounded {
                    expected_rounded.insert(number);
                }
                rows.push(sample_usage_row(number, rounded));
            }
            parts.push(Part { file_id, rows });
        }
        let export = Export {
            parts,
            claimed_rows: budget.rows_read(),
        };
        prop_assert_eq!(export.row_count(), budget.rows_read());
        prop_assert_eq!(export.rounded_rows(), expected_rounded);
    }

    #[test]
    fn key_lookup_batches_preserves_order_and_respects_page_limit(
        keys in proptest::collection::vec(
            ("[0-9]{12}", "[a-z0-9-]{1,12}", "[a-z0-9-]{1,16}"),
            0..25,
        ),
        page_limit in 0usize..=10,
    ) {
        let effective_limit = page_limit.max(1);
        let batches: Vec<_> = key_lookup_batches(&keys, page_limit).collect();
        for (index, batch) in batches.iter().enumerate() {
            prop_assert!(!batch.is_empty());
            prop_assert!(batch.len() <= effective_limit);
            if index.saturating_add(1) < batches.len() {
                prop_assert_eq!(batch.len(), effective_limit);
            }
        }
        let flattened: Vec<CandidateKey> = batches
            .into_iter()
            .flatten()
            .map(|(account, region, id)| (account.to_owned(), region.to_owned(), id.to_owned()))
            .collect();
        prop_assert_eq!(flattened, keys);
    }
}
