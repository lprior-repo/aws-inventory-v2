use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_account_seed_batch_is_rejected_atomically() -> TestResult {
    run(async |store, pool, _| {
        let result = store
            .seed_works(&[work("mixed", ACCOUNT_A)?, work("mixed", ACCOUNT_B)?])
            .await;
        assert!(matches!(result, Err(StoreError::Invalid(_))));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn manifest_replay_preserves_owner_and_start_time() -> TestResult {
    run(async |store, pool, _| {
        let sweep = manifest(store, "immutable", ACCOUNT_A).await?;
        sqlx::query("UPDATE inventory.sweeps SET started_at=123 WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .execute(pool)
            .await?;
        store.create_sweep_manifest(&sweep, ACCOUNT_A).await?;
        assert!(matches!(
            store.create_sweep_manifest(&sweep, ACCOUNT_B).await,
            Err(StoreError::AccountMismatch(_, Some(_)))
        ));
        let row: (String, i64) =
            sqlx::query_as("SELECT account,started_at FROM inventory.sweeps WHERE sweep_id=$1")
                .bind(sweep.as_str())
                .fetch_one(pool)
                .await?;
        assert_eq!(row, (ACCOUNT_A.to_owned(), 123));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn manifest_and_existing_legacy_queue_must_agree() -> TestResult {
    run(async |store, _, _| {
        store.seed_works(&[work("legacy", ACCOUNT_A)?]).await?;
        let sweep = SweepId::new("legacy".to_owned())?;
        assert_eq!(discover(store, ACCOUNT_A).await?, Some(sweep.clone()));
        assert_eq!(discover(store, ACCOUNT_B).await?, None);
        assert!(matches!(
            store.create_sweep_manifest(&sweep, ACCOUNT_B).await,
            Err(StoreError::AccountMismatch(_, Some(_)))
        ));
        assert!(matches!(
            store
                .resume_sweep(&sweep, &AccountId::parse(ACCOUNT_A)?)
                .await,
            Err(StoreError::AccountMismatch(_, None))
        ));
        store.create_sweep_manifest(&sweep, ACCOUNT_A).await?;
        store
            .resume_sweep(&sweep, &AccountId::parse(ACCOUNT_A)?)
            .await?;
        assert!(store.claim(&sweep, 100, 10_000).await?.is_some());
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completed_sweep_identity_cannot_be_reused_for_another_account() -> TestResult {
    run(async |store, pool, _| {
        collect(store, "old", ACCOUNT_A, Vec::new()).await?;
        let sweep = SweepId::new("old".to_owned())?;
        assert!(matches!(
            store.seed_works(&[work("old", ACCOUNT_B)?]).await,
            Err(StoreError::AccountMismatch(_, Some(_)))
        ));
        assert!(matches!(
            store
                .resume_sweep(&sweep, &AccountId::parse(ACCOUNT_B)?)
                .await,
            Err(StoreError::AccountMismatch(_, Some(_)))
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
async fn foreign_child_rolls_back_observations_and_checkpoint() -> TestResult {
    run(async |store, pool, _| {
        store.seed_works(&[work("parent", ACCOUNT_A)?]).await?;
        let lease = claim(store, "parent", 100).await?;
        let mut page = support::page(
            lease,
            vec![observation(ACCOUNT_A, "item", "value")?],
            true,
            None,
            101,
        );
        page.children.push(work("parent", ACCOUNT_B)?);
        assert!(matches!(
            store.commit_page(page).await,
            Err(StoreError::Invalid(_))
        ));
        let counts: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.resources),\
             (SELECT count(*) FROM inventory.work_queue),\
             (SELECT count(*) FROM inventory.scope_outcomes)",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(counts, (0, 1, 0));
        assert_eq!(discover(store, ACCOUNT_B).await?, None);
        Ok(())
    })
    .await
}
