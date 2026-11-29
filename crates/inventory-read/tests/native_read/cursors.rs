use crate::*;
use inventory_read::{Cursor, ReadError};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_cursor_traverses_all_accounts_and_resumes_in_a_new_reader() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let first = reader(&fixture).await?;
    let query = first.prepare(all())?;
    let cancel = CancellationToken::new();
    let page = first.live_page(&query, None, page_size(2), &cancel).await?;
    let token = page.next.ok_or("missing next cursor")?.as_str().to_owned();
    let mut keys: Vec<_> = page.rows.into_iter().map(|row| row.key).collect();
    first.close().await;
    let second = reader(&fixture).await?;
    let resumed = second
        .live_page(&query, Some(&Cursor::parse(&token)?), page_size(2), &cancel)
        .await?;
    assert!(resumed.next.is_none());
    keys.extend(resumed.rows.into_iter().map(|row| row.key));
    assert_eq!(keys.len(), 4);
    assert!(keys.windows(2).all(|pair| pair.first() < pair.get(1)));
    assert_eq!(keys, collect_keys(&second).await?);
    second.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_cursor_rejects_different_query_database_and_catalog() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let other = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let other_reader = crate::reader(&other).await?;
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let page = reader
        .live_page(&query, None, page_size(1), &cancel)
        .await?;
    let token = page.next.ok_or("cursor")?;
    let changed = reader.prepare(QuerySpec {
        text: Some("shared".into()),
        ..all()
    })?;
    assert!(matches!(
        reader
            .live_page(&changed, Some(&token), page_size(1), &cancel)
            .await,
        Err(ReadError::CursorContract)
    ));
    assert!(matches!(
        other_reader
            .live_page(&query, Some(&token), page_size(1), &cancel)
            .await,
        Err(ReadError::CursorContract)
    ));
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
        .bind(vec![0_u8; 32])
        .execute(&fixture.pool)
        .await?;
    assert!(matches!(
        reader
            .live_page(&query, Some(&token), page_size(1), &cancel)
            .await,
        Err(ReadError::CursorContract)
    ));
    reader.close().await;
    other_reader.close().await;
    fixture.finish().await?;
    other.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_page_has_no_header_dependency_on_tags_or_typed_records() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query("DELETE FROM inventory.tags")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("UPDATE inventory.kinds SET table_name='missing_'||table_name")
        .execute(&fixture.pool)
        .await?;
    let reader = reader(&fixture).await?;
    let rows = collect_keys(&reader).await?;
    assert_eq!(rows.len(), 4);
    reader.close().await;
    fixture.finish().await
}
