#![allow(clippy::panic_in_result_fn)]

use super::support::{Fixture, TestResult};
use inventory_control::{Contract, ControlStore, Error, Id, JobState, Options, OptionsSpec};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn simultaneous_identical_submissions_commit_exactly_one_job() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let key = Id::new();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..24 {
        let store = fixture.store.clone();
        let lease_copy = lease.clone();
        let key_copy = key.clone();
        tasks.spawn(async move { store.submit(&lease_copy, &key_copy, "same input").await });
    }
    let mut created = 0_u32;
    let mut id = None;
    while let Some(result) = tasks.join_next().await {
        let (job, deduplicated) = result??;
        if !deduplicated {
            created = created.saturating_add(1);
        }
        if let Some(present_id) = &id {
            assert_eq!(&job.id, present_id);
        } else {
            id = Some(job.id);
        }
    }
    assert_eq!(created, 1);
    assert_eq!(fixture.store.status().await?.retained, 1);
    assert_eq!(fixture.store.events(0, 64).await?.0.len(), 1);
    assert!(matches!(
        fixture.store.submit(&lease, &key, "different").await,
        Err(Error::Invalid(_))
    ));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn competing_submissions_cannot_overrun_queue_capacity() -> TestResult {
    let fixture = Fixture::new(OptionsSpec {
        queue_capacity: 8,
        ..OptionsSpec::default()
    })
    .await?;
    let lease = fixture.store.acquire().await?;
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..24 {
        let store = fixture.store.clone();
        let lease_copy = lease.clone();
        tasks.spawn(async move { store.submit(&lease_copy, &Id::new(), "").await });
    }
    let mut accepted = 0_u32;
    let mut rejected = 0_u32;
    while let Some(joined) = tasks.join_next().await {
        match joined? {
            Ok(_) => accepted = accepted.saturating_add(1),
            Err(Error::QueueFull) => rejected = rejected.saturating_add(1),
            Err(error) => return Err(error.into()),
        }
    }
    assert_eq!((accepted, rejected), (8, 16));
    let status = fixture.store.status().await?;
    assert_eq!((status.queued, status.running, status.retained), (8, 0, 8));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn admission_and_claim_stop_after_drain_but_deduplication_still_resolves() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let key = Id::new();
    let (job, _) = fixture.store.submit(&lease, &key, "").await?;
    fixture.store.drain(&lease).await?;
    assert!(!fixture.store.status().await?.accepting);
    assert!(matches!(
        fixture.store.submit(&lease, &Id::new(), "").await,
        Err(Error::Draining)
    ));
    assert!(matches!(
        fixture.store.claim(&lease).await,
        Err(Error::Draining)
    ));
    let (same, dedup) = fixture.store.submit(&lease, &key, "").await?;
    assert!(dedup);
    assert_eq!(same.id, job.id);
    fixture.store.release(&lease).await?;
    let replacement = fixture.store.acquire().await?;
    let claim = fixture
        .store
        .claim(&replacement)
        .await?
        .ok_or("pending job lost after drain")?;
    assert_eq!(claim.job.id, job.id);
    fixture
        .store
        .finish(&replacement, &claim, JobState::Complete, None, None)
        .await?;
    fixture.store.release(&replacement).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn service_name_cannot_silently_rebind_to_another_plan() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let incompatible = ControlStore::open(
        &fixture.url,
        fixture.name.clone(),
        Contract::new(&[9; 32], &[2; 32], 0, 1)?,
        Options::new(OptionsSpec::default())?,
    )
    .await;
    assert!(matches!(incompatible, Err(Error::ContractMismatch)));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn history_eviction_is_bounded_and_explicitly_ends_idempotency_retention() -> TestResult {
    let fixture = Fixture::new(OptionsSpec {
        queue_capacity: 1,
        retained_jobs: 2,
        ..OptionsSpec::default()
    })
    .await?;
    let lease = fixture.store.acquire().await?;
    let first_key = Id::new();
    let mut first_id = None;
    for index in 0..4 {
        let key = if index == 0 {
            first_key.clone()
        } else {
            Id::new()
        };
        let (job, _) = fixture.store.submit(&lease, &key, "").await?;
        if index == 0 {
            first_id = Some(job.id);
        }
        let claim = fixture.store.claim(&lease).await?.ok_or("missing claim")?;
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, None)
            .await?;
        assert!(fixture.store.status().await?.retained <= 2);
    }
    let resolved_first_id = first_id.ok_or("first ID missing")?;
    assert!(matches!(
        fixture.store.job(&resolved_first_id).await,
        Err(Error::NotFound)
    ));
    let (new, dedup) = fixture.store.submit(&lease, &first_key, "").await?;
    assert!(!dedup);
    assert_ne!(new.id, resolved_first_id);
    assert_eq!(fixture.store.status().await?.retained, 2);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}
