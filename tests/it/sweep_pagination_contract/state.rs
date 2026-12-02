use super::*;
use cmdb_view::Database;
use inventory_read::model::{PageRequest, ResourceFilter, ResourcePage};
use sqlx::{PgPool, postgres::PgPoolOptions};

pub(super) struct Summary {
    pub(super) code: i32,
    pub(super) writes: u64,
    pub(super) rows: u64,
    pub(super) complete: u64,
    pub(super) partial: u64,
    pub(super) failed: u64,
    pub(super) pending: u64,
    pub(super) requests: u64,
    pub(super) pages: u64,
    pub(super) claims: u64,
    pub(super) never_throttled: u64,
}

pub(super) fn assert_summary(output: &Output, expected: &Summary) -> Result<()> {
    assert_eq!(
        output.status.code(),
        Some(expected.code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    super::stdout::assert(std::str::from_utf8(&output.stdout)?, expected)?;
    Ok(())
}

async fn page(database: &TestDatabase) -> Result<ResourcePage> {
    Ok(Database::open(database.url())
        .await?
        .page(
            &ResourceFilter::default(),
            PageRequest {
                limit: 100,
                after: None,
            },
        )
        .await?)
}

pub(super) async fn assert_resources(database: &TestDatabase, ids: &[&str]) -> Result<()> {
    let page = page(database).await?;
    assert_eq!(page.total_matching, u64::try_from(ids.len())?);
    assert_eq!(page.next, None);
    assert_eq!(page.resources.len(), ids.len());
    for (resource, expected_id) in page.resources.iter().zip(ids.iter().copied()) {
        let scalar = match scalar_item(resource.record.root())? {
            Some(ValueRef::Text(value)) => value,
            _ => anyhow::bail!("persisted scalar item was not a text value"),
        };
        assert_eq!(resource.key.account.as_str(), ACCOUNT);
        assert_eq!(resource.key.region.as_str(), REGION);
        assert_eq!(resource.key.kind.as_str(), KIND);
        assert_eq!(resource.key.id.as_str(), expected_id);
        assert_eq!(scalar, expected_id);
    }
    Ok(())
}

pub(super) async fn assert_nested_resources(database: &TestDatabase, owner: FieldId) -> Result<()> {
    let page = page(database).await?;
    assert_eq!(page.total_matching, 3);
    let actual = page
        .resources
        .iter()
        .map(|resource| {
            let owner = match resource.record.root().get_field(owner)? {
                Some(ValueRef::Text(owner)) => owner,
                _ => anyhow::bail!("nested owner was not retained on the instance"),
            };
            Ok((
                resource.key.account.as_str(),
                resource.key.region.as_str(),
                resource.key.kind.as_str(),
                resource.key.id.as_str(),
                owner,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(
        actual,
        vec![
            (
                ACCOUNT,
                REGION,
                "AWS::ApiOnly::NestedEc2Instance",
                "i-owned-one",
                ACCOUNT
            ),
            (
                ACCOUNT,
                REGION,
                "AWS::ApiOnly::NestedEc2Instance",
                "i-owned-three",
                ACCOUNT
            ),
            (
                ACCOUNT,
                REGION,
                "AWS::ApiOnly::NestedEc2Instance",
                "i-owned-two",
                ACCOUNT
            ),
        ]
    );
    let pool = readonly_pool(database.url()).await?;
    let tags = sqlx::query_as::<_, (String, String, String)>(
        "SELECT id, tag_key, tag_value FROM inventory.tags ORDER BY id, tag_key",
    )
    .fetch_all(&pool)
    .await?;
    pool.close().await;
    assert_eq!(
        tags,
        vec![
            (
                "i-owned-one".to_owned(),
                "Name".to_owned(),
                "owned-one".to_owned()
            ),
            (
                "i-owned-three".to_owned(),
                "Name".to_owned(),
                "owned-three".to_owned()
            ),
            (
                "i-owned-two".to_owned(),
                "Name".to_owned(),
                "owned-two".to_owned()
            ),
        ]
    );
    Ok(())
}

pub(super) async fn expire_leases(database: &TestDatabase) -> Result<()> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE state=1")
        .execute(&pool)
        .await?;
    pool.close().await;
    Ok(())
}

pub(super) async fn assert_queue(
    database: &TestDatabase,
    active: i64,
    outcomes: &[(&str, i64)],
    digests: i64,
) -> Result<()> {
    let pool = readonly_pool(database.url()).await?;
    let pending: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_queue WHERE state IN(0,1)")
            .fetch_one(&pool)
            .await?;
    let cursor_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory.work_queue WHERE state IN(0,1) AND token IS NOT NULL",
    )
    .fetch_one(&pool)
    .await?;
    let stored = sqlx::query_as::<_, (String, i64)>(
        "SELECT outcome, COUNT(*) FROM inventory.scope_outcomes GROUP BY outcome ORDER BY outcome",
    )
    .fetch_all(&pool)
    .await?;
    let token_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_tokens")
        .fetch_one(&pool)
        .await?;
    pool.close().await;
    assert_eq!(
        (pending, cursor_count, token_count),
        (active, active, digests)
    );
    assert_eq!(
        stored,
        outcomes
            .iter()
            .map(|(outcome, count)| ((*outcome).to_owned(), *count))
            .collect::<Vec<_>>()
    );
    Ok(())
}

async fn readonly_pool(url: &str) -> Result<PgPool> {
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET default_transaction_read_only=on")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(url)
        .await?)
}
