use super::*;
use inventory_engine::inventory::ProjectionSnapshotRead;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn distinct_accounts_can_admit_claim_and_commit_concurrently() -> TestResult {
    run(async |store, pool, _| {
        let sweep_a = manifest(store, "parallel-a", ACCOUNT_A).await?;
        let sweep_b = manifest(store, "parallel-b", ACCOUNT_B).await?;
        let works_a = [work("parallel-a", ACCOUNT_A)?];
        let works_b = [work("parallel-b", ACCOUNT_B)?];
        tokio::try_join!(store.seed_works(&works_a), store.seed_works(&works_b))?;
        assert_eq!(discover(store, ACCOUNT_A).await?, Some(sweep_a.clone()));
        assert_eq!(discover(store, ACCOUNT_B).await?, Some(sweep_b.clone()));
        assert!(matches!(
            store.discover_active_sweep().await,
            Err(StoreError::MultipleActiveSweeps)
        ));
        let (leases_a, leases_b) = tokio::try_join!(
            store.claim_batch(&sweep_a, 100, 10_000, 4),
            store.claim_batch(&sweep_b, 100, 10_000, 4),
        )?;
        let page_a = support::page(
            leases_a.into_iter().next().ok_or("missing A lease")?,
            vec![observation(ACCOUNT_A, "same-id", "a")?],
            true,
            None,
            101,
        );
        let page_b = support::page(
            leases_b.into_iter().next().ok_or("missing B lease")?,
            vec![observation(ACCOUNT_B, "same-id", "b")?],
            true,
            None,
            101,
        );
        let (result_a, result_b) =
            tokio::try_join!(store.commit_page(page_a), store.commit_page(page_b))?;
        assert_eq!(result_a.stats.resources_inserted, 1);
        assert_eq!(result_b.stats.resources_inserted, 1);
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT account,f_1 FROM inventory.thing_table ORDER BY account")
                .fetch_all(pool)
                .await?;
        assert_eq!(
            rows,
            [
                (ACCOUNT_A.to_owned(), "a".to_owned()),
                (ACCOUNT_B.to_owned(), "b".to_owned())
            ]
        );
        assert_eq!(discover(store, ACCOUNT_A).await?, None);
        assert_eq!(discover(store, ACCOUNT_B).await?, None);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn simultaneous_competing_sweeps_for_one_account_admit_exactly_one() -> TestResult {
    run(async |store, pool, _| {
        let left = [work("race-left", ACCOUNT_A)?];
        let right = [work("race-right", ACCOUNT_A)?];
        let (left, right) = tokio::join!(store.seed_works(&left), store.seed_works(&right));
        assert!(matches!(
            (left, right),
            (Ok(()), Err(StoreError::ActiveSweepConflict))
                | (Err(StoreError::ActiveSweepConflict), Ok(()))
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 1);
        assert!(discover(store, ACCOUNT_A).await?.is_some());
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn simultaneous_accounts_cannot_bind_the_same_sweep_id() -> TestResult {
    run(async |store, pool, _| {
        let sweep = SweepId::new("manifest-race".to_owned())?;
        let (left, right) = tokio::join!(
            store.create_sweep_manifest(&sweep, ACCOUNT_A),
            store.create_sweep_manifest(&sweep, ACCOUNT_B),
        );
        assert!(matches!(
            (left, right),
            (Ok(()), Err(StoreError::AccountMismatch(_, Some(_))))
                | (Err(StoreError::AccountMismatch(_, Some(_))), Ok(()))
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.sweeps")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn simultaneous_legacy_queues_cannot_bind_the_same_sweep_id() -> TestResult {
    run(async |store, pool, _| {
        let left = [work("queue-race", ACCOUNT_A)?];
        let right = [work("queue-race", ACCOUNT_B)?];
        let (left, right) = tokio::join!(store.seed_works(&left), store.seed_works(&right));
        assert!(matches!(
            (left, right),
            (Ok(()), Err(StoreError::AccountMismatch(_, Some(_))))
                | (Err(StoreError::AccountMismatch(_, Some(_))), Ok(()))
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn projection_snapshot_remains_stable_while_another_account_commits() -> TestResult {
    run(async |store, _, _| {
        collect(
            store,
            "snapshot-a",
            ACCOUNT_A,
            vec![observation(ACCOUNT_A, "a", "a")?],
        )
        .await?;
        let mut snapshot = store.begin_projection_snapshot().await?;
        assert_eq!(snapshot.resources(None, 100).await?.len(), 1);
        collect(
            store,
            "snapshot-b",
            ACCOUNT_B,
            vec![observation(ACCOUNT_B, "b", "b")?],
        )
        .await?;
        assert_eq!(snapshot.resources(None, 100).await?.len(), 1);
        snapshot.finish().await?;
        assert_eq!(store.projection_resources(None, 100).await?.len(), 2);
        Ok(())
    })
    .await
}
