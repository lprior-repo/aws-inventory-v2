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

use super::support::{Fixture, TestResult};
use super::*;
use inventory_core::inventory::ScopeOutcome;

async fn seed_pair(fixture: &Fixture) -> TestResult {
    for ordinal in 0..2 {
        fixture
            .store
            .seed_works(&[WorkSpec::new(
                fixture.sweep.clone(),
                fixture.scope_for(ordinal)?,
                None,
                Vec::new(),
            )?])
            .await?;
    }
    Ok(())
}

async fn reject_second_claim(fixture: &Fixture) -> TestResult<sqlx::PgPool> {
    let pool = crate::test_store::reader(&fixture.database).await?;
    sqlx::raw_sql(
        "CREATE FUNCTION inventory.reject_second_claim() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF NEW.state=1 AND OLD.state=0 AND EXISTS (
                 SELECT 1 FROM inventory.work_queue WHERE sweep_id=NEW.sweep_id AND state=1
             ) THEN
                 RAISE EXCEPTION 'second-claim fault';
             END IF;
             RETURN NEW;
         END;
         $$;
         CREATE TRIGGER reject_second_claim BEFORE UPDATE ON inventory.work_queue
           FOR EACH ROW EXECUTE FUNCTION inventory.reject_second_claim();",
    )
    .execute(&pool)
    .await?;
    Ok(pool)
}

async fn recover_complete(fixture: &Fixture) -> TestResult<i64> {
    let lease = fixture
        .store
        .claim(&fixture.sweep, now_ms()?, fixture.lease_ms)
        .await?
        .ok_or("released work is not immediately recoverable")?;
    let generation = lease.generation();
    fixture
        .store
        .finish_scope(lease, ScopeOutcome::Complete, now_ms()?, None)
        .await?;
    Ok(generation)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_batch_claim_fails_when_a_row_update_is_rejected_then_no_lease_commits() -> TestResult
{
    let fixture = Fixture::new("fail-batch-claim").await?;
    seed_pair(&fixture).await?;
    let pool = reject_second_claim(&fixture).await?;
    let error =
        draining::admission::claim_some(&fixture.store, &fixture.sweep, fixture.lease_ms, 4, true)
            .await
            .err()
            .ok_or("batch claim unexpectedly succeeded")?;
    assert!(matches!(&error, SweepError::Store(_)));
    assert!(format!("{error:?}").contains("second-claim fault"));
    let before = fixture.store.sweep_summary(&fixture.sweep).await?;
    assert_eq!(before.partial_scopes, 0);
    assert_eq!(before.work_pending, 2);
    let active: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM work_queue WHERE state=1")
        .fetch_one(&pool)
        .await?;
    assert_eq!(active, 0, "failed batch claim left a lease active");
    let generations = [
        recover_complete(&fixture).await?,
        recover_complete(&fixture).await?,
    ];
    assert_eq!(generations, [1, 1]);
    assert_eq!(
        fixture
            .store
            .sweep_summary(&fixture.sweep)
            .await?
            .work_pending,
        0
    );
    pool.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_pending_scopes_when_claimed_as_a_batch_then_the_limit_and_depth_are_reported()
-> TestResult {
    let fixture = Fixture::new("claim-some-limits").await?;
    seed_pair(&fixture).await?;
    let first =
        draining::admission::claim_some(&fixture.store, &fixture.sweep, fixture.lease_ms, 1, true)
            .await?;
    let rest =
        draining::admission::claim_some(&fixture.store, &fixture.sweep, fixture.lease_ms, 4, false)
            .await?;
    let empty =
        draining::admission::claim_some(&fixture.store, &fixture.sweep, fixture.lease_ms, 4, true)
            .await?;
    assert_eq!(first.len(), 1);
    assert_eq!(rest.first().and_then(|lease| lease.pending_work()), None);
    assert_eq!(
        first.first().and_then(|lease| lease.pending_work()),
        Some(2)
    );
    assert_eq!(rest.len(), 1);
    assert_ne!(
        first.first().map(|lease| lease.scope()),
        rest.first().map(|lease| lease.scope())
    );
    assert!(empty.is_empty());
    fixture.finish().await
}

#[test]
fn given_pages_in_flight_when_a_claim_returns_nothing_then_progress_reports_an_empty_queue()
-> TestResult {
    let (sender, mut receiver) = tokio::sync::mpsc::channel(4);
    let progress = crate::control::Progress::new(Some(sender));
    let (depth, in_flight) = draining::admission::queue_report(None, 3, 0);
    progress.queue(depth, in_flight);
    let (next_depth, next_in_flight) = draining::admission::queue_report(Some(40), 3, 5);
    progress.queue(next_depth, next_in_flight);
    assert_eq!(
        receiver.try_recv()?,
        crate::control::ProgressEvent::Queue {
            pending: 0,
            in_flight: 3
        }
    );
    assert_eq!(
        receiver.try_recv()?,
        crate::control::ProgressEvent::Queue {
            pending: 32,
            in_flight: 8
        }
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn batch_ledger_releases_every_claim_and_never_reuses_ids() -> TestResult {
    let fixture = Fixture::new("ledger-batch").await?;
    seed_pair(&fixture).await?;
    let owned = draining::admission::Owned::default();
    for start in [0, 2] {
        let leases = draining::admission::claim_some(
            &fixture.store,
            &fixture.sweep,
            fixture.lease_ms,
            2,
            false,
        )
        .await?;
        assert_eq!(leases.len(), 2);
        assert_eq!(owned.admit_batch(&leases)?, start..start + 2);
        assert_eq!(owned.in_flight(), 2);
        let cleanup = owned.take();
        assert_eq!(cleanup.len(), leases.len());
        for (saved, claimed) in cleanup.into_iter().zip(leases) {
            assert_eq!(saved.scope(), claimed.scope());
            assert_eq!(saved.generation(), claimed.generation());
            fixture.store.release_lease(saved).await?;
        }
        assert!(owned.take().is_empty());
    }
    fixture.finish().await
}
