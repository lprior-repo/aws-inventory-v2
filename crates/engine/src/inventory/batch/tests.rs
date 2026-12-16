use super::*;
use crate::inventory::{SweepId, WorkLease, WorkSpec};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ROW_LIMITS: [usize; 6] = [100_000, 10_000, 10_000, 50_000, 50_000, 10_000];

fn scope(index: usize) -> Result<ScopeKey, inventory_core::inventory::InventoryError> {
    ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("fixture")?,
        OperationId::parse(&format!("Describe{index}"))?,
        None,
    )
}

fn lease(index: usize) -> Result<WorkLease, Box<dyn std::error::Error>> {
    let scope = scope(index)?;
    Ok(WorkLease {
        sweep: SweepId::new("batch-count-fixture".into())?,
        payload: crate::inventory::work::LeasePayload::shared(scope, Vec::new(), Vec::new()),
        generation: 1,
        token: None,
        lease_until_ms: 100,
        pending_work: None,
        coordinator: None,
    })
}

fn page(index: usize) -> Result<BatchCommit, Box<dyn std::error::Error>> {
    Ok(BatchCommit {
        page: crate::inventory::PageCommit {
            lease: lease(index)?,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: vec![WorkSpec::new(
                SweepId::new("batch-count-fixture".into())?,
                scope(index + 100)?,
                None,
                Vec::new(),
            )?],
            done: true,
            observed_at_ms: 1,
        },
        keep_ms: None,
    })
}

fn finish(index: usize) -> Result<WorkCommit, Box<dyn std::error::Error>> {
    Ok(WorkCommit::Finish(ScopeFinish {
        lease: lease(index)?,
        outcome: ScopeOutcome::Complete,
        observed_at_ms: 1,
        detail: None,
    }))
}

fn row_counts(index: usize, count: usize) -> [usize; 6] {
    std::array::from_fn(|slot| usize::from(slot == index) * count)
}

#[test]
fn each_row_limit_accepts_exact_limit_and_rejects_one_more_transactionally() -> TestResult {
    for (index, limit) in ROW_LIMITS.into_iter().enumerate() {
        let mut counts = BatchCounts::default();
        counts.add_counts(row_counts(index, limit), 0, false)?;
        let admitted = counts;
        assert_eq!(counts.rows, row_counts(index, limit));
        assert!(matches!(
            counts.add_counts(row_counts(index, 1), 0, false),
            Err(StoreError::Invalid(
                "commit batch payload or row counts exceed bounds"
            ))
        ));
        assert_eq!(counts, admitted);
    }
    Ok(())
}

#[test]
fn payload_and_independent_item_limits_admit_exact_bound_and_reject_overflow() -> TestResult {
    let mut payload = BatchCounts::default();
    payload.add_counts([0; 6], MAX_COMMIT_BATCH_BYTES, false)?;
    let admitted_payload = payload;
    assert_eq!(payload.payload_bytes(), MAX_COMMIT_BATCH_BYTES);
    assert!(matches!(
        payload.add_counts([0; 6], 1, false),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(payload, admitted_payload);

    let item = WorkCommit::Page(page(90)?);
    let mut items = BatchCounts::default();
    std::iter::repeat_n((), MAX_COMMIT_BATCH_PAGES).try_for_each(|()| items.try_add_work(&item))?;
    assert_eq!(items.items(), MAX_COMMIT_BATCH_PAGES);
    let admitted_items = items;
    assert!(matches!(
        items.try_add_work(&item),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(items, admitted_items);
    Ok(())
}

#[test]
fn checked_counter_overflow_has_exact_error_and_does_not_mutate_accumulator() {
    let mut counts = BatchCounts {
        rows: [usize::MAX, 0, 0, 0, 0, 0],
        ..BatchCounts::default()
    };
    let admitted = counts;
    assert!(matches!(
        counts.add_counts([1, 0, 0, 0, 0, 0], 0, false),
        Err(StoreError::Invalid("commit batch size overflow"))
    ));
    assert_eq!(counts, admitted);
    assert!(matches!(
        add(usize::MAX, 1),
        Err(StoreError::Invalid("commit batch size overflow"))
    ));
}

#[test]
fn rejected_item_and_invalid_terminal_finish_leave_existing_counts_unchanged() -> TestResult {
    let mut counts = BatchCounts::default();
    counts.try_add(&page(1)?)?;
    let admitted = counts;
    let mut invalid = page(2)?;
    invalid.keep_ms = Some(0);
    assert!(matches!(
        counts.try_add(&invalid),
        Err(StoreError::Invalid("invalid lease interval"))
    ));
    assert_eq!(counts, admitted);

    let mut invalid_finish = finish(3)?;
    if let WorkCommit::Finish(item) = &mut invalid_finish {
        item.observed_at_ms = -1;
    }
    assert!(matches!(
        counts.try_add_work(&invalid_finish),
        Err(StoreError::Invalid("negative observation timestamp"))
    ));
    assert_eq!(counts, admitted);
    Ok(())
}

#[test]
fn cached_partition_merge_matches_sequential_validated_mixed_inputs() -> TestResult {
    let work = [
        WorkCommit::Page(page(1)?),
        finish(2)?,
        WorkCommit::Page(page(3)?),
        finish(4)?,
    ];
    let mut sequential = BatchCounts::default();
    work.iter()
        .try_for_each(|item| sequential.try_add_work(item))?;

    let mut first_partition = BatchCounts::default();
    work.iter()
        .take(2)
        .try_for_each(|item| first_partition.try_add_work(item))?;
    let mut second_partition = BatchCounts::default();
    work.iter()
        .skip(2)
        .try_for_each(|item| second_partition.try_add_work(item))?;
    let mut merged = first_partition;
    merged.try_merge(&second_partition)?;

    assert_eq!(merged, sequential);
    assert_eq!(merged.pages(), 2);
    assert_eq!(merged.items(), 4);
    assert_eq!(merged.rows[5], 2);
    assert_eq!(
        merged.payload_bytes(),
        work.iter()
            .map(WorkCommit::payload_bytes)
            .sum::<Result<usize, _>>()?
    );
    Ok(())
}

#[test]
fn merging_accumulators_checks_cumulative_limits_without_changing_receiver() -> TestResult {
    let mut left = BatchCounts::default();
    left.add_counts([100_000, 0, 0, 0, 0, 0], 0, false)?;
    let mut right = BatchCounts::default();
    right.add_counts([1, 0, 0, 0, 0, 0], 0, false)?;
    let admitted = left;
    assert!(matches!(
        left.try_merge(&right),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(left, admitted);
    Ok(())
}
