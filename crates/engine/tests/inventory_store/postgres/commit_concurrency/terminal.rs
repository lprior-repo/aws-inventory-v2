use super::*;
use inventory_core::inventory::{Region, ScopeOutcome};
use inventory_engine::inventory::{BatchCommit, WorkLease};

pub(super) fn regional_work(sweep: &str, region: &str) -> TestResult<WorkSpec> {
    let base = work(sweep, A, &[])?;
    Ok(WorkSpec::new(
        base.sweep().clone(),
        ScopeKey::new(
            AccountId::parse(A)?,
            Region::parse(region)?,
            base.scope().service().clone(),
            base.scope().operation().clone(),
            None,
        )?,
        None,
        Vec::new(),
    )?)
}

fn regional_observation(region: &str, id: &str) -> TestResult<Observation> {
    let mut resource = key(A, id)?;
    resource.region = Region::parse(region)?;
    Ok(Observation::new(
        resource,
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(1)?),
            Value::Text(id.into()),
        )])))?,
        &Exclusions::none(),
        None,
    )?)
}

async fn seed(store: &PgStore, sweep: &str, regions: &[&str]) -> TestResult<Vec<WorkLease>> {
    let sweep_id = SweepId::new(sweep.into())?;
    store.create_sweep_manifest(&sweep_id, A).await?;
    let works = regions
        .iter()
        .map(|region| regional_work(sweep, region))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    Ok(store
        .claim_batch(&sweep_id, 100, 10_000, u16::try_from(regions.len())?)
        .await?)
}

async fn initial_west(store: &PgStore) -> TestResult {
    let lease = seed(store, "initial-west", &["us-west-2"])
        .await?
        .into_iter()
        .next()
        .ok_or("west lease absent")?;
    store
        .commit_page(support::page(
            lease,
            vec![regional_observation("us-west-2", "west")?],
            true,
            None,
            101,
        ))
        .await?;
    Ok(())
}

async fn lock_west(tx: &mut Transaction<'_, Postgres>) -> TestResult {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended(ROW($1::text,'us-west-2'::text,'AWS::Example::Thing'::text)::text,14))")
        .bind(A).execute(&mut **tx).await?;
    Ok(())
}

async fn shared(tx: &mut Transaction<'_, Postgres>) -> TestResult {
    sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_listing_with_other_pending_work_neither_escalates_nor_locks_other_account_groups()
-> TestResult {
    run(async |store, pool, _| {
        initial_west(store).await?;
        let mut leases = seed(store, "nonfinal-listing", &["us-east-1", "us-west-2"])
            .await?
            .into_iter();
        let east = leases.next().ok_or("east lease absent")?;
        assert_eq!(east.scope().region().as_str(), "us-east-1");
        let mut guard = pool.begin().await?;
        shared(&mut guard).await?;
        lock_west(&mut guard).await?;
        let page = support::page(
            east,
            vec![regional_observation("us-east-1", "east")?],
            true,
            None,
            101,
        );
        let result = tokio::time::timeout(Duration::from_secs(3), store.commit_page(page)).await;
        guard.rollback().await?;
        assert_eq!(result??.stats.resources_inserted, 1);
        let misses: i64 = sqlx::query_scalar(
            "SELECT missing_complete FROM inventory.resource_scopes WHERE id='west'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(misses, 0);
        let west = leases.next().ok_or("west lease absent")?;
        store
            .commit_page(support::page(west, Vec::new(), true, None, 102))
            .await?;
        let misses: i64 = sqlx::query_scalar(
            "SELECT missing_complete FROM inventory.resource_scopes WHERE id='west'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(misses, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn nonfinal_finish_scope_uses_shared_gate_and_does_not_enumerate_resource_groups()
-> TestResult {
    run(async |store, pool, _| {
        initial_west(store).await?;
        let lease = seed(store, "nonfinal-finish", &["us-east-1", "us-west-2"])
            .await?
            .into_iter()
            .next()
            .ok_or("east lease absent")?;
        let mut guard = pool.begin().await?;
        shared(&mut guard).await?;
        lock_west(&mut guard).await?;
        let result = tokio::time::timeout(
            Duration::from_secs(3),
            store.finish_scope(lease, ScopeOutcome::Failed, 101, Some("source unavailable")),
        )
        .await;
        guard.rollback().await?;
        assert_eq!(result??.resources_deleted, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn final_parent_page_with_new_children_stays_shared_and_preserves_pending_work() -> TestResult
{
    run(async |store, pool, _| {
        let lease = seed(store, "new-child", &["us-east-1"])
            .await?
            .into_iter()
            .next()
            .ok_or("lease absent")?;
        let mut page = support::page(lease, Vec::new(), true, None, 101);
        page.children.push(regional_work("new-child", "us-west-2")?);
        let mut guard = pool.begin().await?;
        shared(&mut guard).await?;
        let result = tokio::time::timeout(Duration::from_secs(3), store.commit_page(page)).await;
        guard.rollback().await?;
        result??;
        let states: Vec<i64> = sqlx::query_scalar(
            "SELECT state FROM inventory.work_queue WHERE sweep_id='new-child' ORDER BY scope_key",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(states, [2, 0]);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn already_completed_child_does_not_hide_a_real_queue_drain() -> TestResult {
    run(async |store, pool, _| {
        let mut leases = seed(store, "completed-child", &["us-east-1", "us-west-2"]).await?.into_iter();
        let east = leases.next().ok_or("east lease absent")?;
        let west = leases.next().ok_or("west lease absent")?;
        store.finish_scope(west, ScopeOutcome::Complete, 101, None).await?;
        let mut page = support::page(east, Vec::new(), true, None, 102);
        page.children.push(regional_work("completed-child", "us-west-2")?);
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        shared(&mut guard).await?;
        let driver = async {
            let observed = wait_blocked(pool, blocker, 1).await;
            guard.rollback().await?;
            observed?;
            Ok::<_, Box<dyn std::error::Error>>(())
        };
        let (result, observed) = tokio::join!(store.commit_page(page), driver);
        result?;
        observed?;
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE sweep_id='completed-child' AND state<>2").fetch_one(pool).await?;
        assert_eq!(pending, 0);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn fresh_recheck_after_escalation_sees_newly_admitted_work_before_account_enumeration()
-> TestResult {
    run(async |store, pool, _| {
        initial_west(store).await?;
        let lease = seed(store, "rechecked-drain", &["us-east-1"])
            .await?
            .into_iter()
            .next()
            .ok_or("lease absent")?;
        let mut compatibility = pool.begin().await?;
        let blocker = pid(&mut compatibility).await?;
        shared(&mut compatibility).await?;
        let mut west = pool.begin().await?;
        lock_west(&mut west).await?;
        let driver = async {
            let result = async {
                wait_blocked(pool, blocker, 1).await?;
                store
                    .seed_works(&[regional_work("rechecked-drain", "us-west-2")?])
                    .await?;
                Ok::<_, Box<dyn std::error::Error>>(())
            }
            .await;
            compatibility.rollback().await?;
            result
        };
        let writing = store.commit_page(support::page(lease, Vec::new(), true, None, 101));
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(writing, driver)
        })
        .await;
        west.rollback().await?;
        let (written, observed) = result?;
        written?;
        observed?;
        let misses: i64 = sqlx::query_scalar(
            "SELECT missing_complete FROM inventory.resource_scopes WHERE id='west'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(misses, 0);
        assert_eq!(
            store
                .sweep_summary(&SweepId::new("rechecked-drain".into())?)
                .await?
                .work_pending,
            1
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn batch_that_closes_all_listings_completes_each_sweep_once() -> TestResult {
    run(async |store, pool, _| {
        initial_west(store).await?;
        for (sweep, deleted) in [("all-listings-one", 0), ("all-listings-two", 1)] {
            let leases = seed(store, sweep, &["us-east-1", "us-west-2"]).await?;
            let batch: Vec<_> = leases
                .into_iter()
                .map(|lease| BatchCommit {
                    page: support::page(lease, Vec::new(), true, None, 101),
                    keep_ms: None,
                })
                .collect();
            let results = store.commit_batch(&batch).await?;
            assert_eq!(results.len(), 2);
            assert_eq!(
                results
                    .first()
                    .ok_or("first result absent")?
                    .0
                    .stats
                    .resources_deleted,
                0
            );
            assert_eq!(
                results
                    .last()
                    .ok_or("last result absent")?
                    .0
                    .stats
                    .resources_deleted,
                deleted
            );
            assert_eq!(
                store
                    .sweep_summary(&SweepId::new(sweep.into())?)
                    .await?
                    .work_pending,
                0
            );
        }
        let resources: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
            .fetch_one(pool)
            .await?;
        assert_eq!(resources, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn concurrent_last_listings_serialize_the_empty_transition_without_early_absence()
-> TestResult {
    run(async |store, pool, url| {
        initial_west(store).await?;
        let mut leases = seed(store, "concurrent-last", &["us-east-1", "us-west-2"])
            .await?
            .into_iter();
        let first = support::page(
            leases.next().ok_or("first lease absent")?,
            Vec::new(),
            true,
            None,
            101,
        );
        let second = support::page(
            leases.next().ok_or("second lease absent")?,
            Vec::new(),
            true,
            None,
            101,
        );
        let peer = PgStore::open(url, PgWriteConfig::default()).await?;
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(store.commit_page(first), peer.commit_page(second))
        })
        .await;
        peer.close().await;
        let (first, second) = result?;
        first?;
        second?;
        let misses: i64 = sqlx::query_scalar(
            "SELECT missing_complete FROM inventory.resource_scopes WHERE id='west'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(misses, 1);
        assert_eq!(
            store
                .sweep_summary(&SweepId::new("concurrent-last".into())?)
                .await?
                .work_pending,
            0
        );
        Ok(())
    })
    .await
}
