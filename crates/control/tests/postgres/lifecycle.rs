use super::support::{Fixture, TestResult};
use inventory_control::{Error, Id, JobState, OptionsSpec, Report};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn queued_cancellation_is_terminal_without_ever_being_claimed() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let cancelled = fixture.store.cancel(&lease, &job.id).await?;
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert_eq!(cancelled.attempt, 0);
    assert!(fixture.store.claim(&lease).await?.is_none());
    let again = fixture.store.cancel(&lease, &job.id).await?;
    assert_eq!(again.finished_ms, cancelled.finished_ms);
    assert_eq!(fixture.store.events(0, 64).await?.0.len(), 2);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancel_before_completion_wins_and_completion_before_cancel_is_preserved() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture.store.cancel(&lease, &job.id).await?;
    assert!(fixture.store.cancellation_requested(&claim).await?);
    assert_eq!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, None)
            .await?
            .state,
        JobState::Cancelled
    );
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture
        .store
        .finish(&lease, &claim, JobState::Complete, None, None)
        .await?;
    assert_eq!(
        fixture.store.cancel(&lease, &job.id).await?.state,
        JobState::Complete
    );
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reports_publish_with_completion_and_support_bounded_chunks() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    assert!(matches!(
        fixture.store.report_header(&job.id).await,
        Err(Error::ReportUnavailable)
    ));
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    let report = Report::encode(&vec!["abcdefgh".repeat(64); 1024], 1_048_576)?;
    let finished = fixture
        .store
        .finish(
            &lease,
            &claim,
            JobState::Partial,
            Some("partial_scopes"),
            Some(&report),
        )
        .await?;
    assert_eq!(
        usize::try_from(finished.report_bytes)?,
        report.bytes().len()
    );
    let (bytes, hash) = fixture.store.report_header(&job.id).await?;
    assert_eq!(bytes, finished.report_bytes);
    assert_eq!(hash.len(), 64);
    let mut restored = Vec::new();
    let mut offset = 0_u32;
    while offset < bytes {
        let chunk = fixture.store.report_chunk(&job.id, offset, 4096).await?;
        assert!(!chunk.is_empty() && chunk.len() <= 4096);
        offset = offset
            .checked_add(u32::try_from(chunk.len())?)
            .ok_or("offset")?;
        restored.extend_from_slice(&chunk);
    }
    assert_eq!(restored, report.bytes());
    assert!(
        fixture
            .store
            .report_chunk(&job.id, 0, 65_537)
            .await
            .is_err()
    );
    assert!(matches!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, None)
            .await,
        Err(Error::LeaseLost)
    ));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn prune_never_removes_pending_jobs_and_cascades_only_terminal_history() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (first, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture
        .store
        .finish(&lease, &claim, JobState::Complete, None, None)
        .await?;
    let (queued, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    assert_eq!(fixture.store.prune(&lease, i64::MAX, 64).await?, 1);
    assert!(matches!(
        fixture.store.job(&first.id).await,
        Err(Error::NotFound)
    ));
    assert_eq!(fixture.store.job(&queued.id).await?.state, JobState::Queued);
    assert_eq!(fixture.store.events(0, 64).await?.0.len(), 1);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn keyset_job_pages_have_no_duplicates_or_missing_tail() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let mut expected = Vec::new();
    for _ in 0..7 {
        expected.push(fixture.store.submit(&lease, &Id::new(), "").await?.0.id);
    }
    let mut ids = Vec::new();
    let mut cursor = 0;
    for _ in 0..4 {
        let (jobs, next) = fixture.store.jobs(cursor, 2).await?;
        for job in jobs {
            ids.push(job.id);
        }
        match next {
            Some(next) => cursor = next,
            None => break,
        }
    }
    assert_eq!(ids, expected);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}
