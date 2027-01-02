use super::*;
use crate::inventory::{BatchCommit, PageCommit, ScopeFinish, WorkLease};
use inventory_core::inventory::{OperationId, Region, ScopeKey, ScopeOutcome, ServiceId};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn lease(account: &str) -> Result<WorkLease, Box<dyn std::error::Error>> {
    Ok(WorkLease {
        sweep: SweepId::new("isolated".into())?,
        payload: crate::inventory::work::LeasePayload::shared(
            ScopeKey::new(
                AccountId::parse(account)?,
                Region::parse("us-east-1")?,
                ServiceId::parse("ec2")?,
                OperationId::parse("DescribeVpcs")?,
                None,
            )?,
            Vec::new(),
            Vec::new(),
        ),
        generation: 1,
        token: None,
        lease_until_ms: 10_000,
        pending_work: None,
        coordinator: None,
    })
}

fn finish() -> Result<WorkCommit, Box<dyn std::error::Error>> {
    Ok(WorkCommit::Finish(ScopeFinish {
        lease: lease("123456789012")?,
        outcome: ScopeOutcome::Inaccessible,
        observed_at_ms: 1,
        detail: Some("fixture".to_owned()),
        carry_forward: None,
    }))
}

fn stage(items: usize, payload_bytes: usize) -> Result<StagedWork, Box<dyn std::error::Error>> {
    let lease = lease("123456789012")?;
    Ok(StagedWork::new(
        lease.scope().account().clone(),
        lease.sweep().clone(),
        StageLimits {
            items: NonZeroUsize::new(items).ok_or("zero items")?,
            payload_bytes: NonZeroUsize::new(payload_bytes).ok_or("zero bytes")?,
        },
    ))
}

#[test]
fn exact_payload_and_item_bounds_admit_ordered_owned_work() -> TestResult {
    let cancel = CancellationToken::new();
    let page = WorkCommit::Page(BatchCommit {
        page: PageCommit {
            lease: lease("123456789012")?,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: Some(vec![1, 2, 3]),
            continuation_digest: Some([1; 32]),
            children: Vec::new(),
            done: false,
            observed_at_ms: 1,
        },
        keep_ms: None,
    });
    let finish = finish()?;
    let budget = page
        .payload_bytes()?
        .checked_add(finish.payload_bytes()?)
        .ok_or("overflow")?;
    let mut stage = stage(2, budget)?;
    let Some(original) = (match &page {
        WorkCommit::Page(value) | WorkCommit::PageWithExpectedChildren { item: value, .. } => {
            value.page.next_token.as_ref().map(Vec::as_ptr)
        }
        WorkCommit::Finish(_) => None,
    }) else {
        return Err("missing token".into());
    };
    stage.prepare(page, &cancel)?.commit();
    stage.prepare(finish, &cancel)?.commit();
    assert!(matches!(
        stage.into_items(&cancel)?.as_slice(),
        [WorkCommit::Page(page_page), WorkCommit::Finish(_)]
            if page_page.page.next_token.as_ref().map(Vec::as_ptr) == Some(original)
    ));
    Ok(())
}

#[test]
fn rejection_discards_the_prefix_for_both_budgets() -> TestResult {
    let cancel = CancellationToken::new();
    let bytes = finish()?.payload_bytes()?;
    let mut count_stage = stage(1, bytes.saturating_mul(2))?;
    count_stage.prepare(finish()?, &cancel)?.commit();
    assert!(matches!(
        count_stage.prepare(finish()?, &cancel),
        Err(StageError::Items)
    ));
    assert!(matches!(
        count_stage.into_items(&cancel),
        Err(StageError::Closed)
    ));

    let mut bytes_stage = stage(2, bytes.saturating_mul(2).saturating_sub(1))?;
    bytes_stage.prepare(finish()?, &cancel)?.commit();
    assert!(matches!(
        bytes_stage.prepare(finish()?, &cancel),
        Err(StageError::Payload)
    ));
    assert!(matches!(
        bytes_stage.into_items(&cancel),
        Err(StageError::Closed)
    ));
    Ok(())
}

#[test]
fn cancellation_and_abandoned_queue_transition_cannot_publish_a_prefix() -> TestResult {
    let cancel = CancellationToken::new();
    let mut abandoned = stage(2, 5_000)?;
    abandoned.prepare(finish()?, &cancel)?.commit();
    drop(abandoned.prepare(finish()?, &cancel)?);
    assert!(matches!(
        abandoned.into_items(&cancel),
        Err(StageError::Closed)
    ));

    let mut interrupted = stage(2, 5_000)?;
    interrupted.prepare(finish()?, &cancel)?.commit();
    cancel.cancel();
    assert!(matches!(
        interrupted.into_items(&cancel),
        Err(StageError::Cancelled)
    ));
    Ok(())
}

#[test]
fn foreign_leases_do_not_leave_a_publishable_prefix() -> TestResult {
    let cancel = CancellationToken::new();
    let mut stage = stage(2, 5_000)?;
    stage.prepare(finish()?, &cancel)?.commit();
    let WorkCommit::Finish(mut item) = finish()? else {
        return Err("missing finish".into());
    };
    item.lease = lease("222222222222")?;
    assert!(matches!(
        stage.prepare(WorkCommit::Finish(item), &cancel),
        Err(StageError::ForeignWork)
    ));
    assert!(matches!(stage.into_items(&cancel), Err(StageError::Closed)));
    Ok(())
}
