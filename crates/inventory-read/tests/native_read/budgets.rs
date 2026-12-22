use crate::*;
use futures_util::FutureExt;
use inventory_read::ReadError;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_header_byte_budget_terminates_without_skipping_the_next_key() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query("UPDATE inventory.resources SET name=$1")
        .bind("x".repeat(500))
        .execute(&fixture.pool)
        .await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let budget = PageBudget {
        max_rows: 100,
        max_bytes: 1024,
    };
    let mut cursor = None;
    let mut keys = Vec::new();
    for _ in 0..5 {
        let page = reader
            .live_page(&query, cursor.as_ref(), budget, &cancel)
            .await?;
        assert!(page.retained_bytes <= 1024);
        assert_eq!(page.rows.len(), 1);
        keys.extend(page.rows.into_iter().map(|row| row.key));
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(keys.len(), 4);
    assert!(cursor.is_none());
    sqlx::query("UPDATE inventory.resources SET name=$1")
        .bind("x".repeat(10_000))
        .execute(&fixture.pool)
        .await?;
    assert!(matches!(
        reader.live_page(&query, None, budget, &cancel).await,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::ResourceBudget
        ))
    ));
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_reader_pool_and_snapshot_lifetimes_are_bounded() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let max_snapshot_age = Duration::from_secs(60);
    let reader = Reader::open(
        fixture.url(),
        ReaderOptions {
            max_connections: 1,
            acquire_timeout: Duration::from_secs(5),
            max_snapshot_age,
            ..ReaderOptions::default()
        },
    )
    .await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let mut held = reader.snapshot(&query, &cancel).await?;
    let blocked = reader.snapshot(&query, &cancel).await;
    assert!(
        matches!(
            &blocked,
            Err(ReadError::Native(
                inventory_read::native::NativeReadError::Sql(sqlx::Error::PoolTimedOut)
            ))
        ),
        "second snapshot must time out acquiring capacity: {:?}",
        blocked.as_ref().err()
    );
    let alive: i32 = sqlx::query_scalar("SELECT 42")
        .fetch_one(&fixture.pool)
        .await?;
    assert_eq!(alive, 42);
    tokio::time::pause();
    tokio::time::advance(max_snapshot_age).await;
    let expired = held.page(None, page_size(1), &cancel).now_or_never();
    tokio::time::resume();
    assert!(matches!(
        expired,
        Some(Err(ReadError::Native(
            inventory_read::native::NativeReadError::SnapshotExpired
        )))
    ));
    assert_eq!(collect_keys(&reader).await?.len(), 4);
    drop(held);
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_statement_deadline_releases_a_blocked_read() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = Reader::open(
        fixture.url(),
        ReaderOptions {
            statement_timeout: Duration::from_millis(30),
            ..ReaderOptions::default()
        },
    )
    .await?;
    let query = reader.prepare(all())?;
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.resources IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let result = tokio::time::timeout(
        Duration::from_secs(2),
        reader.live_page(&query, None, page_size(1), &CancellationToken::new()),
    )
    .await?;
    assert!(matches!(
        result,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::Sql(_)
        ))
    ));
    blocker.rollback().await?;
    assert_eq!(collect_keys(&reader).await?.len(), 4);
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_detail_budget_is_checked_before_large_tags_are_loaded() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query("DROP INDEX IF EXISTS inventory.tags_key_value")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("INSERT INTO inventory.tags SELECT account,region,kind,id,'large',$1 FROM inventory.resources WHERE region='global'")
        .bind("x".repeat(1_048_576)).execute(&fixture.pool).await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let key = support::key("111111111111", "global", 0, "shared")?;
    assert_eq!(collect_keys(&reader).await?.len(), 4);
    assert!(matches!(
        reader
            .detail(&query, &key, 1024, &CancellationToken::new())
            .await,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::ResourceBudget
        ))
    ));
    reader.close().await;
    fixture.finish().await
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_detail_budget_rejection_keeps_the_snapshot_usable() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query("INSERT INTO inventory.tags SELECT account,region,kind,id,'large',$1 FROM inventory.resources WHERE region='global'")
        .bind("x".repeat(65_536)).execute(&fixture.pool).await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let key = support::key("111111111111", "global", 0, "shared")?;
    let cancel = CancellationToken::new();
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    assert!(matches!(
        snapshot.detail(&key, 1024, &cancel).await,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::ResourceBudget
        ))
    ));
    assert!(snapshot.detail(&key, 1_048_576, &cancel).await?.is_some());
    snapshot.finish(&cancel).await?;
    reader.close().await;
    fixture.finish().await
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_reads_reject_drifted_over_limit_tag_lists() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query(
        "INSERT INTO inventory.tags (account,region,kind,id,tag_key,tag_value) SELECT r.account,r.region,r.kind,r.id,'drift-'||generated.tag_number::text,'' FROM inventory.resources r CROSS JOIN generate_series(1,$1) AS generated(tag_number) WHERE r.account='111111111111' AND r.region='global' AND r.id='shared'",
    )
    .bind(i64::try_from(inventory_core::inventory::MAX_RESOURCE_TAGS.saturating_add(1))?)
    .execute(&fixture.pool)
    .await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let key = support::key("111111111111", "global", 0, "shared")?;
    assert!(matches!(
        reader
            .detail(&query, &key, 1_048_576, &CancellationToken::new())
            .await,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::ResourceBudget
        ))
    ));
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("drift.cborseq");
    let result = reader
        .export(
            &query,
            &output,
            inventory_read::ExportOptions {
                projection: inventory_read::ExportProjection::Records,
                ..Default::default()
            },
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        result,
        Err(ReadError::Native(
            inventory_read::native::NativeReadError::ResourceBudget
        ))
    ));
    assert!(!output.try_exists()?);
    reader.close().await;
    fixture.finish().await
}
