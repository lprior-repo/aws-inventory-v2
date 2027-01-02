use crate::worker::projection::row_from_resource;
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{PageRequest, ResourceFilter};
use inventory_read::pg::{Database, Snapshot};
use sqlx::PgPool;
use std::collections::BTreeSet;
use std::error::Error;

const SEED: &str = include_str!("seed.sql");

struct Fixture {
    _database: TestDatabase,
    pool: PgPool,
    snapshot: Snapshot,
}

impl Fixture {
    async fn open() -> Result<Self, Box<dyn Error>> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPool::connect(database.url()).await?;
        sqlx::raw_sql(SEED).execute(&pool).await?;
        let snapshot = Database::open(database.url()).await?.snapshot().await?;
        Ok(Self {
            _database: database,
            pool,
            snapshot,
        })
    }

    async fn count(&self, sql: &'static str) -> Result<u64, Box<dyn Error>> {
        Ok(u64::try_from(
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&self.pool)
                .await?,
        )?)
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn global_search_matches_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let filter = ResourceFilter {
        text: Some("i-001".to_owned()),
        ..ResourceFilter::default()
    };
    let request = PageRequest {
        limit: 100,
        after: None,
    };
    let page = fixture.snapshot.page(&filter, request).await?;
    let shown: BTreeSet<String> = page
        .resources
        .iter()
        .map(|resource| {
            Ok(format!(
                "{}/{}",
                resource.key.account.as_str(),
                resource.key.id.as_str()
            ))
        })
        .collect::<Result<BTreeSet<_>, Box<dyn Error>>>()?;
    assert_eq!(page.total_matching, u64::try_from(shown.len())?);
    let truth = fixture
        .count("SELECT count(*) FROM inventory.resources WHERE (coalesce(name, '') || ' ' || id || ' ' || kind) ILIKE '%i-001%'")
        .await?;
    assert_eq!(page.total_matching, truth);
    let truth_keys: BTreeSet<String> = sqlx::query_scalar(
        "SELECT concat_ws('/', account, id) FROM inventory.resources WHERE (coalesce(name, '') || ' ' || id || ' ' || kind) ILIKE '%i-001%'",
    )
    .fetch_all(&fixture.pool)
    .await?
    .into_iter()
    .collect();
    assert_eq!(shown, truth_keys);
    let rows = page
        .resources
        .iter()
        .map(row_from_resource)
        .collect::<Result<Vec<_>, String>>()?;
    assert_eq!(rows.len(), truth as usize);
    Ok(())
}
