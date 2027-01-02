use crate::data::{Counts, Data};
use crate::worker::projection::row_from_resource;
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::pg::{Database, Snapshot};
use sqlx::PgPool;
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
async fn status_line_matches_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let counts = fixture.snapshot.counts().await?;
    let shown = Counts {
        accounts: counts.accounts,
        regions: counts.regions,
        services: counts.services,
        resources: counts.resources,
    };
    let mut data = Data::default();
    data.set_counts(shown.clone());
    let rows = {
        let request = inventory_read::model::PageRequest {
            limit: 100,
            after: None,
        };
        let page = fixture
            .snapshot
            .page(&inventory_read::model::ResourceFilter::default(), request)
            .await?;
        page.resources
            .iter()
            .map(row_from_resource)
            .collect::<Result<Vec<_>, _>>()?
    };
    data.replace_page(rows, shown.resources, false);
    assert_eq!(
        shown.resources,
        fixture
            .count("SELECT count(*) FROM inventory.resources")
            .await?
    );
    assert_eq!(
        shown.accounts,
        fixture
            .count("SELECT count(DISTINCT account) FROM inventory.resources")
            .await?
    );
    assert_eq!(
        shown.regions,
        fixture
            .count("SELECT count(DISTINCT region) FROM inventory.resources")
            .await?
    );
    assert_eq!(
        shown.services,
        fixture
            .count("SELECT count(DISTINCT split_part(kind, '::', 2)) FROM inventory.resources")
            .await?
    );
    assert_eq!(data.status_line(), format!("{} deployed", shown.resources));
    Ok(())
}
