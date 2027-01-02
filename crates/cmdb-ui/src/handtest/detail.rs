use crate::data::Row;
use crate::worker::projection::row_from_resource;
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{PageRequest, ResourceFilter};
use inventory_read::pg::{Database, Snapshot};
use sqlx::PgPool;
use std::collections::BTreeMap;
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
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn resource_detail_panel_matches_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let request = PageRequest {
        limit: 100,
        after: None,
    };
    let page = fixture
        .snapshot
        .page(&ResourceFilter::default(), request)
        .await?;
    let rows: Vec<Row> = page
        .resources
        .iter()
        .map(row_from_resource)
        .collect::<Result<Vec<_>, _>>()?;
    let detail = rows
        .into_iter()
        .find(|row| row.account == "111111111111" && row.id == "i-001")
        .expect("seeded i-001 detail row");
    let truth: (String, String, String, String, String, i64, i64) = sqlx::query_as(
        "SELECT account, region, kind, id, name, first_seen, last_changed FROM inventory.resources WHERE account='111111111111' AND id='i-001'",
    )
    .fetch_one(&fixture.pool)
    .await?;
    assert_eq!(detail.account, truth.0);
    assert_eq!(detail.region, truth.1);
    assert_eq!(detail.kind, truth.2);
    assert_eq!(detail.id, truth.3);
    assert_eq!(detail.name, truth.4);
    assert_eq!(detail.first_seen_ms, Some(truth.5));
    assert_eq!(detail.last_changed_ms, Some(truth.6));
    let shown_tags: BTreeMap<String, String> = detail
        .tags
        .iter()
        .map(|tag| Ok((tag.key.clone(), tag.value.clone())))
        .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
    let truth_tags = sqlx::query_as::<_, (String, String)>(
        "SELECT tag_key, tag_value FROM inventory.tags WHERE account='111111111111' AND id='i-001' ORDER BY tag_key",
    )
    .fetch_all(&fixture.pool)
    .await?
    .into_iter()
    .collect::<BTreeMap<_, _>>();
    assert_eq!(shown_tags, truth_tags);
    let record_bytes: i64 = sqlx::query_scalar(
        "SELECT length(record) FROM inventory.kind_0 WHERE account='111111111111' AND id='i-001'",
    )
    .fetch_one(&fixture.pool)
    .await?;
    assert_eq!(detail.record_bytes, Some(record_bytes as usize));
    Ok(())
}
