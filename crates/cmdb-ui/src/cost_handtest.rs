use crate::cost::model::build_report;
use inventory_assessment::waste::registry::{CHECKS, Assessment, Disposition};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{PageRequest, ResourceFilter};
use inventory_read::pg::{Database, Snapshot};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::error::Error;

const SEED: &str = include_str!("handtest/seed.sql");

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

    async fn groups(&self, sql: &'static str) -> Result<BTreeMap<String, u64>, Box<dyn Error>> {
        sqlx::query_as::<_, (String, i64)>(sql)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|(value, count)| Ok((value, u64::try_from(count)?)))
            .collect()
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cost_findings_match_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let page = fixture
        .snapshot
        .page(
            &ResourceFilter::default(),
            PageRequest { limit: 100, after: None },
        )
        .await?;
    let check = CHECKS[0];
    let assessments: Vec<Assessment> = page
        .resources
        .iter()
        .map(|resource| Assessment {
            check,
            item: Some(&(resource.key.clone(), resource.record.clone())),
            disposition: Disposition::Finding {
                reason: "handtest",
                age_days: None,
                savings: None,
            },
        })
        .collect();
    let report = build_report(&assessments);
    let truth = fixture
        .count("SELECT count(*) FROM inventory.resources")
        .await?;
    assert_eq!(truth, 13);
    assert_eq!(u64::try_from(report.counts.findings)?, truth);
    assert_eq!(u64::try_from(report.entries.len())?, truth);
    assert_eq!(u64::try_from(report.counts.unpriced)?, truth);
    let shown: BTreeMap<String, u64> = report
        .entries
        .iter()
        .filter_map(|entry| entry.resource.as_ref().map(|key| key.kind.as_str().to_owned()))
        .fold(BTreeMap::new(), |mut acc, kind| {
            *acc.entry(kind).or_default() += 1;
            acc
        })
        .into_iter()
        .map(|(kind, count)| (kind, u64::try_from(count)?))
        .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
    assert_eq!(
        shown,
        fixture
            .groups("SELECT kind, count(*) FROM inventory.resources GROUP BY kind")
            .await?
    );
    Ok(())
}
