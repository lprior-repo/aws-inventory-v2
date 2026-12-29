#![allow(clippy::panic_in_result_fn)]

use super::support::{Fixture, TestResult};
use inventory_control::{ClaimProgress, Error, Id, JobState, OptionsSpec};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn expired_owner_cannot_publish_after_recovery_epoch_changes() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let first = fixture.store.acquire().await?;
    assert!(matches!(fixture.store.acquire().await, Err(Error::Busy)));
    let (job, _) = fixture.store.submit(&first, &Id::new(), "recover").await?;
    let claim = fixture.store.claim(&first).await?.ok_or("claim")?;
    fixture.expire().await?;
    assert!(matches!(
        fixture.store.renew(&first).await,
        Err(Error::LeaseLost)
    ));
    let second = fixture.store.acquire().await?;
    assert_eq!(
        second.epoch(),
        first.epoch().checked_add(1).ok_or("epoch overflow")?
    );
    assert_eq!(fixture.store.job(&job.id).await?.state, JobState::Queued);
    let resumed = fixture
        .store
        .claim(&second)
        .await?
        .ok_or("recovered claim")?;
    assert_eq!(resumed.job.id, job.id);
    assert_eq!(resumed.job.attempt, 2);
    assert!(matches!(
        fixture
            .store
            .finish(&first, &claim, JobState::Complete, None, None)
            .await,
        Err(Error::LeaseLost)
    ));
    assert!(matches!(
        fixture.store.release(&first).await,
        Err(Error::LeaseLost)
    ));
    assert!(matches!(
        fixture
            .store
            .finish(&second, &claim, JobState::Complete, None, None)
            .await,
        Err(Error::LeaseLost)
    ));
    fixture
        .store
        .finish(&second, &resumed, JobState::Complete, None, None)
        .await?;
    let kinds = fixture
        .store
        .events(0, 64)
        .await?
        .0
        .into_iter()
        .map(|e| e.kind)
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        ["submitted", "started", "recovered", "started", "completed"]
    );
    fixture.store.release(&second).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancellation_survives_worker_death_without_restarting_the_job() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture.store.cancel(&lease, &job.id).await?;
    fixture.expire().await?;
    let replacement = fixture.store.acquire().await?;
    let recovered = fixture.store.job(&job.id).await?;
    assert_eq!(recovered.state, JobState::Cancelled);
    assert_eq!(recovered.attempt, 1);
    assert!(recovered.finished_ms.is_some());
    assert!(fixture.store.claim(&replacement).await?.is_none());
    fixture.store.release(&replacement).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_crashes_stop_at_the_configured_attempt_bound() -> TestResult {
    let fixture = Fixture::new(OptionsSpec {
        max_attempts: 2,
        ..OptionsSpec::default()
    })
    .await?;
    let mut lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    for attempt in 1..=2 {
        let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
        assert_eq!(claim.job.attempt, attempt);
        fixture.expire().await?;
        lease = fixture.store.acquire().await?;
    }
    let job = fixture.store.job(&job.id).await?;
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(job.error_code.as_deref(), Some("recovery_exhausted"));
    assert!(fixture.store.claim(&lease).await?.is_none());
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retired_exhausted_job_reports_progress_before_the_next_queued_job() -> TestResult {
    let fixture = Fixture::new(OptionsSpec {
        max_attempts: 1,
        ..OptionsSpec::default()
    })
    .await?;
    let lease = fixture.store.acquire().await?;
    let (exhausted, _) = fixture
        .store
        .submit(&lease, &Id::new(), "exhausted")
        .await?;
    let (runnable, _) = fixture.store.submit(&lease, &Id::new(), "runnable").await?;
    sqlx::query("UPDATE inventory.fleet_control_jobs SET attempt=1 WHERE service=$1 AND id=$2")
        .bind(fixture.name.as_str())
        .bind(exhausted.id.as_str())
        .execute(&fixture.pool)
        .await?;

    assert!(matches!(
        fixture.store.claim_progress(&lease).await?,
        ClaimProgress::Retired
    ));
    assert_eq!(
        fixture.store.job(&exhausted.id).await?.state,
        JobState::Failed
    );
    let claim = match fixture.store.claim_progress(&lease).await? {
        ClaimProgress::Claimed(claim) => claim,
        other => return Err(format!("expected next queued job, got {other:?}").into()),
    };
    assert_eq!(claim.job.id, runnable.id);
    fixture
        .store
        .finish(&lease, &claim, JobState::Complete, None, None)
        .await?;
    let kinds = fixture
        .store
        .events(0, 64)
        .await?
        .0
        .into_iter()
        .map(|event| event.kind)
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            "submitted",
            "submitted",
            "recovery_exhausted",
            "started",
            "completed"
        ]
    );
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_second_claim_cannot_run_concurrently_for_the_same_service() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    fixture.store.submit(&lease, &Id::new(), "one").await?;
    fixture.store.submit(&lease, &Id::new(), "two").await?;
    let first = fixture.store.claim(&lease).await?.ok_or("claim")?;
    assert!(matches!(
        fixture.store.claim(&lease).await,
        Err(Error::Busy)
    ));
    fixture
        .store
        .finish(&lease, &first, JobState::Complete, None, None)
        .await?;
    let second = fixture.store.claim(&lease).await?.ok_or("second claim")?;
    assert_ne!(first.job.id, second.job.id);
    fixture
        .store
        .finish(&lease, &second, JobState::Complete, None, None)
        .await?;
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn expiry_is_rechecked_after_waiting_for_the_owner_row_lock() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let mut blocking = fixture.pool.begin().await?;
    sqlx::query("SELECT name FROM inventory.fleet_control_services WHERE name=$1 FOR UPDATE")
        .bind(fixture.name.as_str())
        .execute(&mut *blocking)
        .await?;
    let mut tasks = tokio::task::JoinSet::new();
    let store = fixture.store.clone();
    let old = lease.clone();
    tasks.spawn(async move { store.renew(&old).await });
    // Establish a lock wait from PostgreSQL's own observable lock state.
    let timeout = tokio::time::Instant::now()
        .checked_add(std::time::Duration::from_secs(3))
        .ok_or("timer overflow")?;
    loop {
        let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE application_name='inventory-control' AND wait_event_type='Lock')").fetch_one(&fixture.pool).await?;
        if blocked {
            break;
        }
        if tokio::time::Instant::now() >= timeout {
            return Err("renew did not block".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    sqlx::query("UPDATE inventory.fleet_control_services SET lease_until=clock_timestamp()-interval '1 second' WHERE name=$1").bind(fixture.name.as_str()).execute(&mut *blocking).await?;
    blocking.commit().await?;
    let result = tasks.join_next().await.ok_or("renew task missing")??;
    assert!(matches!(result, Err(Error::LeaseLost)));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}
