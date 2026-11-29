use crate::*;
use inventory_read::TagSpec;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_filters_are_parameterized_literal_and_composable() -> TestResult {
    let fixture = support::Fixture::new().await?;
    sqlx::query("UPDATE inventory.resources SET name=$1 WHERE account=$2 AND region='global'")
        .bind("Literal %_! ' OR 1=1 雪")
        .bind("111111111111")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("INSERT INTO inventory.tags SELECT account,region,kind,id,$1,$2 FROM inventory.resources WHERE region='global'")
        .bind("environment%_!").bind("production' OR 1=1").execute(&fixture.pool).await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(QuerySpec {
        account: Some("111111111111".into()),
        region: Some("global".into()),
        kind: Some("AWS::Example::Kind0".into()),
        text: Some("%_! ' OR 1=1".into()),
        tag: Some(TagSpec {
            key: "environment%_!".into(),
            value: Some("production' OR 1=1".into()),
        }),
        changed_since_ms: Some(10),
        changed_before_ms: Some(11),
    })?;
    let page = reader
        .live_page(
            &query,
            None,
            PageBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(page.rows.len(), 1);
    assert_eq!(
        page.rows.first().ok_or("row")?.key.region.as_str(),
        "global"
    );
    let wrong_tag = reader.prepare(QuerySpec {
        tag: Some(TagSpec {
            key: "environment%_!".into(),
            value: Some("missing".into()),
        }),
        ..all()
    })?;
    assert!(
        reader
            .live_page(
                &wrong_tag,
                None,
                PageBudget::default(),
                &CancellationToken::new()
            )
            .await?
            .rows
            .is_empty()
    );
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_changed_time_is_inclusive_then_exclusive() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(QuerySpec {
        changed_since_ms: Some(20),
        changed_before_ms: Some(40),
        ..all()
    })?;
    let page = reader
        .live_page(
            &query,
            None,
            PageBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(
        page.rows
            .iter()
            .map(|row| row.last_changed_ms)
            .collect::<Vec<_>>(),
        vec![20, 30]
    );
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_detail_is_filtered_and_matches_the_existing_decoder() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let cancel = CancellationToken::new();
    let key = support::key("111111111111", "global", 0, "shared")?;
    let all = reader.prepare(all())?;
    let detail = reader
        .detail(&all, &key, 1_048_576, &cancel)
        .await?
        .ok_or("detail")?;
    let database = inventory_read::pg::Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    let stored = snapshot
        .detail(&support::root())
        .await?
        .ok_or("existing detail")?;
    snapshot.finish().await?;
    assert_eq!(detail, stored);
    let filtered = reader.prepare(QuerySpec {
        account: Some("222222222222".into()),
        ..crate::all()
    })?;
    assert!(
        reader
            .detail(&filtered, &key, 1_048_576, &cancel)
            .await?
            .is_none()
    );
    reader.close().await;
    fixture.finish().await
}
