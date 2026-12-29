use crate::*;
use inventory_core::inventory::{AccountId, OperationId, ScopeKey, ScopeOutcome, ServiceId};
use inventory_read::ReadError;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_snapshot_pins_updates_deletes_inserts_and_details() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    let first = snapshot.page(None, page_size(2), &cancel).await?;
    let key = first.rows.first().ok_or("row")?.key.clone();
    sqlx::query("UPDATE inventory.resources SET name='new value'")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("DELETE FROM inventory.resources WHERE account='222222222222'")
        .execute(&fixture.pool)
        .await?;
    fixture
        .commit("new-later", "333333333333", "global", 0, &["new"], 50)
        .await?;
    let second = snapshot
        .page(first.next.as_ref(), page_size(2), &cancel)
        .await?;
    assert_eq!(second.rows.len(), 2);
    assert!(
        second
            .rows
            .iter()
            .all(|row| row.key.account.as_str() == "222222222222" && row.name.is_none())
    );
    assert!(
        snapshot
            .detail(&key, 1_048_576, &cancel)
            .await?
            .ok_or("old detail")?
            .name
            .is_none()
    );
    snapshot.finish(&cancel).await?;
    let now = reader
        .live_page(&query, None, PageBudget::default(), &cancel)
        .await?;
    assert_eq!(now.rows.len(), 3);
    assert!(
        now.rows
            .iter()
            .any(|row| row.key.account.as_str() == "333333333333")
    );
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_snapshot_scope_authority_uses_its_pinned_database_view() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    fixture
        .commit("one", "111111111111", "global", 0, &["shared"], 10)
        .await?;
    let reader = inventory_read::native::NativeReader::open(
        fixture.url(),
        inventory_read::native::NativeReadOptions::default(),
    )
    .await?;
    let scope = ScopeKey::new(
        AccountId::parse("111111111111")?,
        inventory_core::inventory::Region::parse("global")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    let missing_scope = ScopeKey::new(
        AccountId::parse("111111111111")?,
        inventory_core::inventory::Region::parse("global")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings9")?,
        None,
    )?;
    let mut pinned = reader.snapshot().await?;
    assert!(pinned.scope_observation(&missing_scope).await?.is_none());
    let initial = pinned
        .scope_observation(&scope)
        .await?
        .ok_or("initial scope")?;
    assert_eq!(initial.outcome, ScopeOutcome::Complete);
    assert_eq!(initial.observed_at_ms, 10);
    assert_eq!(initial.last_complete_at_ms, Some(10));

    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) \
         VALUES ('later-failure','111111111111',20)",
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         SELECT 'later-failure',scope_key,'failed',20 \
         FROM inventory.scope_outcomes WHERE sweep_id='one'",
    )
    .execute(&fixture.pool)
    .await?;

    let still_pinned = pinned
        .scope_observation(&scope)
        .await?
        .ok_or("pinned scope")?;
    assert_eq!(still_pinned, initial);
    pinned.finish().await?;

    let mut latest = reader.snapshot().await?;
    let current = latest
        .scope_observation(&scope)
        .await?
        .ok_or("latest scope")?;
    assert_eq!(current.outcome, ScopeOutcome::Failed);
    assert_eq!(current.observed_at_ms, 20);
    assert_eq!(current.last_complete_at_ms, Some(10));
    latest.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_scope_observation_uses_sweep_start_for_unobserved_coverage() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = inventory_read::native::NativeReader::open(
        fixture.url(),
        inventory_read::native::NativeReadOptions::default(),
    )
    .await?;
    let scope = ScopeKey::new(
        AccountId::parse("111111111111")?,
        inventory_core::inventory::Region::parse("global")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) \
         VALUES ('later-unobserved','111111111111',20)",
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query("UPDATE inventory.sweeps SET started_at=0 WHERE sweep_id<>'later-unobserved'")
        .execute(&fixture.pool)
        .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         SELECT 'later-unobserved',scope_key,'unobserved',15 \
         FROM inventory.scope_outcomes WHERE sweep_id='one'",
    )
    .execute(&fixture.pool)
    .await?;
    let mut snapshot = reader.snapshot().await?;
    let observation = snapshot
        .scope_observation(&scope)
        .await?
        .ok_or("scope observation")?;
    assert_eq!(observation.outcome, ScopeOutcome::Unobserved);
    assert_eq!(observation.observed_at_ms, 20);
    assert_eq!(observation.last_complete_at_ms, Some(10));
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn cancelling_a_blocked_scope_read_discards_only_its_native_snapshot() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = inventory_read::native::NativeReader::open(
        fixture.url(),
        inventory_read::native::NativeReadOptions::default(),
    )
    .await?;
    let scope = ScopeKey::new(
        AccountId::parse("111111111111")?,
        inventory_core::inventory::Region::parse("global")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    let mut snapshot = reader.snapshot().await?;
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.scope_outcomes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    {
        let pending = snapshot.scope_observation(&scope);
        tokio::pin!(pending);
        tokio::select! {
            biased;
            result = &mut pending => return Err(format!("scope read unexpectedly completed: {result:?}").into()),
            result = wait_for_blocked_scope(&fixture.pool) => result?,
        }
    }
    blocker.rollback().await?;
    assert!(matches!(
        snapshot.scope_observation(&scope).await,
        Err(inventory_read::native::NativeReadError::SnapshotExpired)
    ));
    drop(snapshot);
    let next = reader.snapshot().await?;
    next.finish().await?;
    reader.close().await;
    fixture.finish().await
}

async fn wait_for_blocked_scope(pool: &sqlx::PgPool) -> TestResult {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid<>pg_backend_pid() AND wait_event_type='Lock' AND query LIKE 'WITH observations AS (%')",
            )
            .fetch_one(pool)
            .await?;
            if waiting {
                return Ok::<(), sqlx::Error>(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await??;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_snapshot_cursor_cannot_be_resurrected_in_another_session() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let mut first = reader.snapshot(&query, &cancel).await?;
    let token = first
        .page(None, page_size(1), &cancel)
        .await?
        .next
        .ok_or("cursor")?;
    first.finish(&cancel).await?;
    let mut second = reader.snapshot(&query, &cancel).await?;
    assert!(matches!(
        second.page(Some(&token), page_size(1), &cancel).await,
        Err(ReadError::CursorContract)
    ));
    assert!(matches!(
        reader
            .live_page(&query, Some(&token), page_size(1), &cancel)
            .await,
        Err(ReadError::CursorContract)
    ));
    second.finish(&cancel).await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_inflight_detail_cancellation_invalidates_the_transaction_and_reuses_reader()
-> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let key = support::key("111111111111", "global", 0, "shared")?;
    let cancel = CancellationToken::new();
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.resources IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let (result, waiting) = tokio::join!(snapshot.detail(&key, 1_048_576, &cancel), async {
        let waiting = wait_for_blocked_detail(&fixture.pool).await;
        cancel.cancel();
        waiting
    });
    blocker.rollback().await?;
    waiting?;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert!(matches!(
        snapshot
            .page(None, page_size(1), &CancellationToken::new())
            .await,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::SnapshotExpired
        ))
    ));
    drop(snapshot);
    assert_eq!(collect_keys(&reader).await?.len(), 4);
    reader.close().await;
    fixture.finish().await
}

async fn wait_for_blocked_detail(pool: &sqlx::PgPool) -> TestResult {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid<>pg_backend_pid() AND wait_event_type='Lock' AND query LIKE 'SELECT 1 FROM inventory.resources r%')",
            )
            .fetch_one(pool)
            .await?;
            if waiting {
                return Ok::<(), sqlx::Error>(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await??;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_inflight_cancellation_invalidates_the_transaction() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.resources IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let (result, ()) = tokio::join!(snapshot.page(None, page_size(1), &cancel), async {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        cancel.cancel();
    });
    assert!(matches!(result, Err(ReadError::Cancelled)));
    blocker.rollback().await?;
    assert!(
        snapshot
            .page(None, page_size(1), &CancellationToken::new())
            .await
            .is_err()
    );
    drop(snapshot);
    assert_eq!(collect_keys(&reader).await?.len(), 4);
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn postgres_open_times_out_while_reading_schema_version() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.metadata IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let result = inventory_read::pg::Database::open_configured(
        fixture.url(),
        1,
        std::time::Duration::from_millis(250),
    )
    .await;
    assert!(matches!(
        result,
        Err(inventory_read::StoreError::Sql(sqlx::Error::PoolTimedOut))
    ));
    blocker.rollback().await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn reviewed_catalog_rejects_oversized_bytes() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let byte_count = i64::try_from(
        inventory_core::catalog::MAX_CATALOG_BYTES
            .checked_add(1)
            .ok_or("catalog test size overflow")?,
    )?;
    sqlx::query(
        "UPDATE inventory.metadata SET value=decode(repeat('61',$1::integer),'hex') \
         WHERE key='reviewed_catalog'",
    )
    .bind(byte_count)
    .execute(&fixture.pool)
    .await?;
    let database = inventory_read::pg::Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    assert!(matches!(
        snapshot.reviewed_catalog().await,
        Err(inventory_read::StoreError::ReviewedCatalog(
            "exceeds the catalog size bound"
        ))
    ));
    snapshot.finish().await?;
    drop(database);
    fixture.finish().await
}
