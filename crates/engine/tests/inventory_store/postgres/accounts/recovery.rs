use super::*;
use inventory_core::inventory::ScopeOutcome;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn account_resume_fences_expired_owner_without_touching_other_live_account() -> TestResult {
    run(async |store, _, _| {
        let sweep_a = manifest(store, "resume-a", ACCOUNT_A).await?;
        let sweep_b = manifest(store, "resume-b", ACCOUNT_B).await?;
        store.seed_works(&[work("resume-a", ACCOUNT_A)?]).await?;
        store.seed_works(&[work("resume-b", ACCOUNT_B)?]).await?;
        let old_a = claim(store, "resume-a", 100).await?;
        let now = i64::try_from(std::time::UNIX_EPOCH.elapsed()?.as_millis())?;
        let live_b = store
            .claim(&sweep_b, now, 60_000)
            .await?
            .ok_or("missing B lease")?;
        assert!(matches!(
            store
                .resume_sweep(&sweep_b, &AccountId::parse(ACCOUNT_B)?)
                .await,
            Err(StoreError::LiveLease)
        ));
        store
            .resume_sweep(&sweep_a, &AccountId::parse(ACCOUNT_A)?)
            .await?;
        assert!(matches!(
            store
                .commit_page(support::page(old_a, Vec::new(), true, None, 101))
                .await,
            Err(StoreError::StaleLease)
        ));
        let current_a = claim(store, "resume-a", 200).await?;
        tokio::try_join!(
            store.commit_page(support::page(current_a, Vec::new(), true, None, 201)),
            store.commit_page(support::page(live_b, Vec::new(), true, None, now)),
        )?;
        assert_eq!(store.sweep_summary(&sweep_a).await?.complete_scopes, 1);
        assert_eq!(store.sweep_summary(&sweep_b).await?.complete_scopes, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn conflicting_legacy_sweeps_block_only_the_affected_account() -> TestResult {
    run(async |store, pool, _| {
        store.seed_works(&[work("legacy-a", ACCOUNT_A)?]).await?;
        sqlx::query(
            "INSERT INTO inventory.work_queue(sweep_id,scope_key,bindings,context,state,generation,lease_until) \
             SELECT 'legacy-conflict',scope_key,bindings,context,0,0,0 \
             FROM inventory.work_queue WHERE sweep_id='legacy-a'",
        )
        .execute(pool)
        .await?;
        assert!(matches!(
            store.discover_active_sweep_for(&AccountId::parse(ACCOUNT_A)?).await,
            Err(StoreError::MultipleActiveSweeps)
        ));
        collect(store, "unaffected-b", ACCOUNT_B, Vec::new()).await?;
        assert_eq!(discover(store, ACCOUNT_B).await?, None);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completion_never_records_another_accounts_scope_as_unobserved() -> TestResult {
    run(async |store, pool, _| {
        collect(store, "history-b", ACCOUNT_B, Vec::new()).await?;
        collect(store, "history-a", ACCOUNT_A, Vec::new()).await?;
        let foreign: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.scope_outcomes WHERE sweep_id='history-a' \
             AND substring(scope_key FROM 5 FOR 12)<>convert_to($1,'UTF8')",
        )
        .bind(ACCOUNT_A)
        .fetch_one(pool)
        .await?;
        assert_eq!(foreign, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn authority_and_deletion_remain_local_while_another_account_is_live() -> TestResult {
    run(async |store, pool, _| {
        collect(
            store,
            "initial-a",
            ACCOUNT_A,
            vec![observation(ACCOUNT_A, "item", "a")?],
        )
        .await?;
        collect(
            store,
            "initial-b",
            ACCOUNT_B,
            vec![observation(ACCOUNT_B, "item", "b")?],
        )
        .await?;
        store.seed_works(&[work("live-b", ACCOUNT_B)?]).await?;
        let live_b = claim(store, "live-b", 100).await?;
        store.seed_works(&[work("denied-a", ACCOUNT_A)?]).await?;
        store
            .finish_scope(
                claim(store, "denied-a", 100).await?,
                ScopeOutcome::Inaccessible,
                101,
                Some("access denied"),
            )
            .await?;
        let misses: i64 = sqlx::query_scalar(
            "SELECT missing_complete FROM inventory.resource_scopes WHERE account=$1 AND id='item'",
        )
        .bind(ACCOUNT_A)
        .fetch_one(pool)
        .await?;
        assert_eq!(misses, 0);
        collect(store, "absent-a-one", ACCOUNT_A, Vec::new()).await?;
        collect(store, "absent-a-two", ACCOUNT_A, Vec::new()).await?;
        let survivors: Vec<(String, i64)> = sqlx::query_as(
            "SELECT account,missing_complete FROM inventory.resource_scopes ORDER BY account",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(survivors, [(ACCOUNT_B.to_owned(), 0)]);
        store
            .commit_page(support::page(
                live_b,
                vec![observation(ACCOUNT_B, "item", "updated-b")?],
                true,
                None,
                102,
            ))
            .await?;
        let value: String =
            sqlx::query_scalar("SELECT f_1 FROM inventory.thing_table WHERE account=$1")
                .bind(ACCOUNT_B)
                .fetch_one(pool)
                .await?;
        assert_eq!(value, "updated-b");
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completion_does_not_collect_another_accounts_unowned_resource() -> TestResult {
    run(async |store, pool, _| {
        collect(
            store,
            "orphan-b",
            ACCOUNT_B,
            vec![observation(ACCOUNT_B, "item", "b")?],
        )
        .await?;
        sqlx::query("DELETE FROM inventory.resource_scopes WHERE account=$1")
            .bind(ACCOUNT_B)
            .execute(pool)
            .await?;
        collect(store, "finish-a", ACCOUNT_A, Vec::new()).await?;
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM inventory.resources WHERE account=$1")
                .bind(ACCOUNT_B)
                .fetch_one(pool)
                .await?;
        assert_eq!(count, 1);
        Ok(())
    })
    .await
}
