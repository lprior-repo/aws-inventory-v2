use crate::*;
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
async fn native_inflight_detail_cancellation_invalidates_the_transaction_and_reuses_reader(
) -> TestResult {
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
    let (result, waiting) = tokio::join!(
        snapshot.detail(&key, 1_048_576, &cancel),
        async {
            let waiting = wait_for_blocked_detail(&fixture.pool).await;
            cancel.cancel();
            waiting
        }
    );
    blocker.rollback().await?;
    waiting?;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert!(matches!(
        snapshot.page(None, page_size(1), &CancellationToken::new()).await,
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
