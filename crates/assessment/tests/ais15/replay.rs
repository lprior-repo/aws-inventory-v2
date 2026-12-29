use super::{
    Checkpoint, catalog, new_session, page, planned_checkpoint, planned_page_plan, source,
};
use inventory_assessment::snapshot::s15::{
    ChildEvidence, ChildReadiness, ChildUpdate, PageProgress, SessionStatus, SnapshotError,
    SnapshotSession, SourceObservationKey,
};
use inventory_core::catalog::runtime::TokenType;
use inventory_core::inventory::{OperationId, ScopeKey, ScopeOutcome, ServiceId};
use inventory_core::record::Value;
use inventory_engine::inventory::{
    InventoryStore, MemorySweep, MemorySweepLimits, StageLimits, SweepId, SweepSummary, WorkCommit,
    WorkSpec,
};
use std::num::NonZeroUsize;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const AT: i64 = 1_000;
const LEASE_MS: i64 = 10_000;

#[tokio::test]
async fn planned_integer_continuation_rejects_text_without_real_publication() -> TestResult {
    let accepted = source(77)?;
    let rejected = source(78)?;
    let child = queue_scope(&accepted, "ListThings2")?;
    let rejected_child = queue_scope(&rejected, "ListThings3")?;
    let sweep = SweepId::new("ais15-planned-token-type".into())?;
    let queue = queue(&accepted, &sweep).await?;
    let page_plan = planned_page_plan(TokenType::Integer)?;
    let integer_checkpoint = planned_checkpoint(1, Value::Int(7))?;

    accept_and_replay_planned_success(
        &queue,
        &sweep,
        &accepted,
        &child,
        &integer_checkpoint,
        &page_plan,
    )
    .await?;

    let wrong_type_checkpoint = planned_checkpoint(2, Value::Text("7".to_owned()))?;
    let mut invalid = SnapshotSession::new_with_page_plan(
        rejected.clone(),
        std::slice::from_ref(&rejected_child),
        &page_plan,
    )?;
    assert_eq!(
        invalid.accept_page(page(
            &rejected,
            None,
            Some(&integer_checkpoint),
            &[],
            true,
            false
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);
    let update = [ChildUpdate {
        source: &rejected,
        child: &rejected_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        invalid.accept_page(page(
            &rejected,
            Some(&integer_checkpoint),
            Some(&wrong_type_checkpoint),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::InvalidCursor)
    );
    assert_eq!(invalid.accepted_pages(), 1);
    assert_eq!(invalid.status(), SessionStatus::Incomplete);
    assert_eq!(
        invalid.child_readiness(&rejected_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(invalid.take_publication()?, None);
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);
    assert_eq!(
        invalid.accept_page(page(
            &rejected,
            Some(&integer_checkpoint),
            None,
            &update,
            true,
            true,
        )),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(invalid.accepted_pages(), 1);
    assert_eq!(invalid.take_publication()?, None);
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);

    let completed = SweepSummary {
        complete_scopes: 1,
        ..SweepSummary::default()
    };
    assert_eq!(queue.sweep_summary(&sweep).await?, completed);
    let trace = queue.freeze()?;
    assert_eq!(trace.summary(), completed);
    assert!(
        trace
            .seeds()
            .iter()
            .flat_map(|seed| seed.work())
            .map(WorkSpec::scope)
            .eq([&child, &child])
    );
    Ok(())
}

async fn accept_and_replay_planned_success(
    queue: &MemorySweep,
    sweep: &SweepId,
    source: &SourceObservationKey,
    child: &ScopeKey,
    checkpoint: &Checkpoint,
    page_plan: &inventory_core::catalog::runtime::PagePlan,
) -> TestResult {
    accept_two_planned_pages(queue, sweep, source, child, checkpoint, page_plan).await?;
    let lease = queue
        .claim(sweep, AT, LEASE_MS)
        .await?
        .ok_or("missing planned child work")?;
    assert_eq!(lease.scope(), child);
    queue
        .finish_scope(lease, ScopeOutcome::Complete, AT, None)
        .await?;
    let completed = SweepSummary {
        complete_scopes: 1,
        ..SweepSummary::default()
    };
    assert_eq!(queue.sweep_summary(sweep).await?, completed);
    accept_two_planned_pages(queue, sweep, source, child, checkpoint, page_plan).await?;
    assert_eq!(queue.sweep_summary(sweep).await?, completed);
    Ok(())
}

async fn accept_two_planned_pages(
    queue: &MemorySweep,
    sweep: &SweepId,
    source: &SourceObservationKey,
    child: &ScopeKey,
    checkpoint: &Checkpoint,
    page_plan: &inventory_core::catalog::runtime::PagePlan,
) -> TestResult {
    let mut session = SnapshotSession::new_with_page_plan(
        source.clone(),
        std::slice::from_ref(child),
        page_plan,
    )?;
    assert_eq!(
        session.accept_page(page(source, None, Some(checkpoint), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert!(!deliver(queue, sweep, &mut session).await?);
    let update = [ChildUpdate {
        source,
        child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(source, Some(checkpoint), None, &update, true, true))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert!(deliver(queue, sweep, &mut session).await?);
    assert!(!deliver(queue, sweep, &mut session).await?);
    Ok(())
}

#[tokio::test]
async fn planned_string_continuation_completes_and_rejects_repeated_digest() -> TestResult {
    let accepted = source(79)?;
    let rejected = source(80)?;
    let child = queue_scope(&accepted, "ListThings4")?;
    let rejected_child = queue_scope(&rejected, "ListThings5")?;
    let sweep = SweepId::new("ais15-planned-string-token".into())?;
    let queue = queue(&accepted, &sweep).await?;
    let page_plan = planned_page_plan(TokenType::String)?;
    let checkpoint = planned_checkpoint(1, Value::Text("next-page".to_owned()))?;

    accept_and_replay_planned_success(&queue, &sweep, &accepted, &child, &checkpoint, &page_plan)
        .await?;

    let first = planned_checkpoint(1, Value::Text("same-token".to_owned()))?;
    let repeated = planned_checkpoint(2, Value::Text("same-token".to_owned()))?;
    assert_ne!(first.bytes, repeated.bytes);
    assert_eq!(first.digest, repeated.digest);
    let mut invalid = SnapshotSession::new_with_page_plan(
        rejected.clone(),
        std::slice::from_ref(&rejected_child),
        &page_plan,
    )?;
    assert_eq!(
        invalid.accept_page(page(&rejected, None, Some(&first), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);
    let update = [ChildUpdate {
        source: &rejected,
        child: &rejected_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        invalid.accept_page(page(
            &rejected,
            Some(&first),
            Some(&repeated),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(invalid.accepted_pages(), 1);
    assert_eq!(invalid.status(), SessionStatus::Incomplete);
    assert_eq!(
        invalid.child_readiness(&rejected_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(invalid.take_publication()?, None);
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);
    assert_eq!(
        invalid.accept_page(page(&rejected, Some(&first), None, &update, true, true,)),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(invalid.accepted_pages(), 1);
    assert_eq!(invalid.take_publication()?, None);
    assert!(!deliver(&queue, &sweep, &mut invalid).await?);

    let completed = SweepSummary {
        complete_scopes: 1,
        ..SweepSummary::default()
    };
    assert_eq!(queue.sweep_summary(&sweep).await?, completed);
    let trace = queue.freeze()?;
    assert_eq!(trace.summary(), completed);
    assert!(
        trace
            .seeds()
            .iter()
            .flat_map(|seed| seed.work())
            .map(WorkSpec::scope)
            .eq([&child, &child])
    );
    Ok(())
}

#[tokio::test]
async fn failed_queue_seed_keeps_publication_available_for_retry() -> TestResult {
    let source = source(82)?;
    let child = queue_scope(&source, "ListThings6")?;
    let sweep = SweepId::new("ais15-seed-retry".into())?;
    let wrong_sweep = SweepId::new("ais15-seed-retry-wrong".into())?;
    let queue = queue(&source, &sweep).await?;
    let mut session = new_session(source.clone(), std::slice::from_ref(&child))?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(&source, None, None, &update, true, true))?,
        PageProgress::Complete { accepted_pages: 1 }
    );

    assert!(deliver(&queue, &wrong_sweep, &mut session).await.is_err());
    assert_eq!(queue.sweep_summary(&sweep).await?, SweepSummary::default());
    let publication = session
        .take_publication()?
        .expect("publication must be pending after seed failure");
    assert_eq!(publication.native_children()?, vec![child.clone()]);
    assert_eq!(queue.sweep_summary(&sweep).await?, SweepSummary::default());

    assert!(deliver(&queue, &sweep, &mut session).await?);
    assert!(!deliver(&queue, &sweep, &mut session).await?);
    assert_eq!(
        queue.sweep_summary(&sweep).await?,
        SweepSummary {
            work_pending: 1,
            ..SweepSummary::default()
        }
    );
    let lease = queue
        .claim(&sweep, AT, LEASE_MS)
        .await?
        .ok_or("missing retried child work")?;
    assert_eq!(lease.scope(), &child);
    queue
        .finish_scope(lease, ScopeOutcome::Complete, AT, None)
        .await?;
    let trace = queue.freeze()?;
    assert!(
        trace
            .seeds()
            .iter()
            .flat_map(|seed| seed.work())
            .map(WorkSpec::scope)
            .eq([&child])
    );
    Ok(())
}

#[tokio::test]
async fn replay_reuses_the_real_queue_without_stale_or_partial_publication() -> TestResult {
    let accepted = source(75)?;
    let rejected = source(76)?;
    let child = queue_scope(&accepted, "ListThings0")?;
    let other = queue_scope(&rejected, "ListThings1")?;
    let sweep = SweepId::new("ais15-replay".into())?;
    let queue = queue(&accepted, &sweep).await?;
    let checkpoint = Checkpoint::new(1, "next")?;

    accept_two_pages(&queue, &sweep, &accepted, &child, &checkpoint).await?;
    assert_eq!(
        queue.sweep_summary(&sweep).await?,
        SweepSummary {
            work_pending: 1,
            ..SweepSummary::default()
        }
    );
    let lease = queue
        .claim(&sweep, AT, LEASE_MS)
        .await?
        .ok_or("missing child work")?;
    assert_eq!(lease.scope(), &child);
    queue
        .finish_scope(lease, ScopeOutcome::Complete, AT, None)
        .await?;
    let completed = SweepSummary {
        complete_scopes: 1,
        ..SweepSummary::default()
    };
    assert_eq!(queue.sweep_summary(&sweep).await?, completed);

    accept_two_pages(&queue, &sweep, &accepted, &child, &checkpoint).await?;
    assert_eq!(queue.sweep_summary(&sweep).await?, completed);

    reject_loop(&queue, &sweep, &rejected, &other, &checkpoint).await?;
    assert!(queue.claim(&sweep, AT, LEASE_MS).await?.is_none());
    let trace = queue.freeze()?;
    assert_eq!(trace.summary(), completed);
    assert!(matches!(
        trace.work(),
        [WorkCommit::Finish(item)]
            if item.lease.scope() == &child && item.outcome == ScopeOutcome::Complete
    ));
    assert!(
        trace
            .seeds()
            .iter()
            .flat_map(|seed| seed.work())
            .map(WorkSpec::scope)
            .eq([&child, &child])
    );
    Ok(())
}

async fn accept_two_pages(
    queue: &MemorySweep,
    sweep: &SweepId,
    source: &SourceObservationKey,
    child: &ScopeKey,
    checkpoint: &Checkpoint,
) -> TestResult {
    let mut session = new_session(source.clone(), std::slice::from_ref(child))?;
    assert_eq!(
        session.accept_page(page(source, None, Some(checkpoint), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert!(!deliver(queue, sweep, &mut session).await?);
    let update = [ChildUpdate {
        source,
        child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(source, Some(checkpoint), None, &update, true, true))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert!(deliver(queue, sweep, &mut session).await?);
    assert!(!deliver(queue, sweep, &mut session).await?);
    Ok(())
}

async fn reject_loop(
    queue: &MemorySweep,
    sweep: &SweepId,
    source: &SourceObservationKey,
    child: &ScopeKey,
    checkpoint: &Checkpoint,
) -> TestResult {
    let mut session = new_session(source.clone(), std::slice::from_ref(child))?;
    assert_eq!(
        session.accept_page(page(source, None, Some(checkpoint), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert!(!deliver(queue, sweep, &mut session).await?);
    let update = [ChildUpdate {
        source,
        child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(
            source,
            Some(checkpoint),
            Some(checkpoint),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(session.accepted_pages(), 1);
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert_eq!(
        session.child_readiness(child),
        Some(ChildReadiness::Pending)
    );
    assert!(!deliver(queue, sweep, &mut session).await?);
    assert_eq!(
        session.accept_page(page(source, Some(checkpoint), None, &update, true, true)),
        Err(SnapshotError::Blocked)
    );
    assert!(!deliver(queue, sweep, &mut session).await?);
    Ok(())
}

async fn deliver(
    queue: &MemorySweep,
    sweep: &SweepId,
    session: &mut SnapshotSession,
) -> TestResult<bool> {
    let Some(publication) = session.take_publication()? else {
        return Ok(false);
    };
    publication.validate_source_mapping(&[])?;
    let children = publication.native_children()?;
    let works = children
        .iter()
        .map(|scope| WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new()))
        .collect::<Result<Vec<_>, _>>()?;
    queue.seed_works(&works).await?;
    session.acknowledge_publication()?;
    Ok(true)
}

async fn queue(source: &SourceObservationKey, sweep: &SweepId) -> TestResult<MemorySweep> {
    let account = &source.resource().account;
    let (registry, _) = catalog::registry(7, None)?;
    let items = NonZeroUsize::new(4).ok_or("invalid fixture item bound")?;
    let bytes = NonZeroUsize::new(16_384).ok_or("invalid fixture byte bound")?;
    let limits = MemorySweepLimits {
        queue_scopes: items,
        queue_tokens: items,
        queue_bytes: bytes,
        stage: StageLimits {
            items,
            payload_bytes: bytes,
        },
        seed_items: items,
        seed_bytes: bytes,
    };
    let queue = MemorySweep::new(account.clone(), registry, limits, CancellationToken::new());
    queue.create_sweep_manifest(sweep, account).await?;
    Ok(queue)
}

pub(super) fn queue_scope(source: &SourceObservationKey, operation: &str) -> TestResult<ScopeKey> {
    let key = source.resource();
    Ok(ScopeKey::new(
        key.account.clone(),
        key.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse(operation)?,
        Some(key.clone()),
    )?)
}
