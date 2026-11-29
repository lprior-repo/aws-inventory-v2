use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn incoming_candidate_committed_during_group_wait_forces_a_fresh_lock_plan() -> TestResult {
    run_with(cross_registry()?, concurrent_insertion).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dependency_reread_uses_read_committed_even_when_new_connections_default_to_repeatable_read()
-> TestResult {
    run_with(cross_registry()?, async |store, pool, url| {
        // quote_ident comes from PostgreSQL, and this unique fixture database
        // is dropped by run_with; no other database or role default is changed.
        let database: String = sqlx::query_scalar("SELECT quote_ident(current_database())")
            .fetch_one(pool)
            .await?;
        let statement = format!(
            "ALTER DATABASE {database} SET default_transaction_isolation='repeatable read'"
        );
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(pool)
            .await?;
        concurrent_insertion(store, pool, url).await
    })
    .await
}

async fn concurrent_insertion(store: &PgStore, pool: &PgPool, url: &DatabaseUrl) -> TestResult {
    collect_target(store, "reread-initial-b", B, "not-the-target").await?;
    let value = arn(B);
    let mut source = page(
        store,
        "reread-new-a",
        A,
        vec![observation(A, "source", "source-name")?],
        &[&value],
        false,
    )
    .await?;
    source.unresolved.push(reference(A, B, "references")?);
    let target = page(
        store,
        "reread-change-b",
        B,
        vec![observation(B, "target", &value)?],
        &[],
        false,
    )
    .await?;
    let peer = PgStore::open(url, PgWriteConfig::default()).await?;
    let mut outbox = pool.begin().await?;
    let publication_pid = pid(&mut outbox).await?;
    sqlx::query("SELECT pg_advisory_xact_lock(14,1)")
        .execute(&mut *outbox)
        .await?;
    let driver = async {
        let source_pid = match wait_blocked(pool, publication_pid, 1).await {
            Ok(waiters) => *waiters.first().ok_or("source writer not waiting")?,
            Err(error) => {
                outbox.rollback().await?;
                return Err(error);
            }
        };
        // Queue a source-group blocker BEFORE allowing the source commit. Its
        // lock is granted when A commits; B then must discover A in a fresh
        // snapshot, roll back its initial B-only plan, and wait for this lock.
        let mut source_group = pool.begin().await?;
        let source_group_pid = pid(&mut source_group).await?;
        let source_guard = async {
            lock_group(&mut source_group, A).await?;
            let witnessed = wait_blocked(pool, source_group_pid, 1).await;
            source_group.rollback().await?;
            witnessed.map(|_| ())
        };
        let publish = async {
            let waiting = wait_blocked(pool, source_pid, 2).await;
            outbox.rollback().await?;
            waiting.map(|_| ())
        };
        let (guarded, target, published) =
            tokio::join!(source_guard, peer.commit_page(target), publish);
        guarded?;
        target?;
        published?;
        Ok(())
    };
    let (source, driver) = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::join!(store.commit_page(source), driver)
    })
    .await?;
    peer.close().await;
    source?;
    driver?;
    assert_eq!(
        endpoints(pool).await?,
        [(B.to_owned(), "target".to_owned())]
    );
    let seen: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.resource_scopes WHERE account=$1 AND id='target'",
    )
    .bind(B)
    .fetch_one(pool)
    .await?;
    assert_eq!(seen, 1, "retry must not duplicate scope ownership");
    Ok(())
}
