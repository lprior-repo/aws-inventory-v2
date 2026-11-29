use super::*;
use inventory_engine::inventory::PgWriteConfig;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn opening_a_legacy_database_adds_the_account_index_without_changing_work() -> TestResult {
    run(async |store, pool, url| {
        store
            .seed_works(&[work("legacy-index", ACCOUNT_A)?])
            .await?;
        sqlx::query("DROP INDEX inventory.work_queue_active_account")
            .execute(pool)
            .await?;
        let reopened = PgStore::open(url, PgWriteConfig::default()).await?;
        let index: Option<String> =
            sqlx::query_scalar("SELECT to_regclass('inventory.work_queue_active_account')::text")
                .fetch_one(pool)
                .await?;
        assert!(index.is_some());
        assert_eq!(
            discover(&reopened, ACCOUNT_A).await?,
            Some(SweepId::new("legacy-index".to_owned())?)
        );
        let version: Vec<u8> =
            sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='schema_version'")
                .fetch_one(pool)
                .await?;
        assert_eq!(version, b"14");
        reopened.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn account_discovery_uses_the_partial_index_among_ten_thousand_accounts() -> TestResult {
    run(async |store, pool, _| {
        store.seed_works(&[work("account-index", ACCOUNT_A)?]).await?;
        sqlx::query(
            "INSERT INTO inventory.work_queue(sweep_id,scope_key,bindings,state,generation,lease_until) \
             SELECT 'other-'||i,decode('0000000c','hex')||convert_to(lpad(i::text,12,'0'),'UTF8')||substring(w.scope_key FROM 17), \
             w.bindings,0,0,0 FROM generate_series(1,10000) g(i) \
             CROSS JOIN inventory.work_queue w WHERE w.sweep_id='account-index'",
        )
        .execute(pool)
        .await?;
        sqlx::query("ANALYZE inventory.work_queue").execute(pool).await?;
        let rows: Vec<(String,)> = sqlx::query_as(
            "EXPLAIN (COSTS OFF) SELECT DISTINCT sweep_id FROM inventory.work_queue \
             WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 \
             ORDER BY sweep_id LIMIT 2",
        )
        .bind(ACCOUNT_A.as_bytes())
        .fetch_all(pool)
        .await?;
        let plan = rows.into_iter().map(|(line,)| line).collect::<Vec<_>>().join("\n");
        assert!(plan.contains("work_queue_active_account"), "{plan}");
        assert!(!plan.contains("Seq Scan"), "{plan}");
        assert_eq!(discover(store, ACCOUNT_A).await?, Some(SweepId::new("account-index".to_owned())?));
        Ok(())
    })
    .await
}
