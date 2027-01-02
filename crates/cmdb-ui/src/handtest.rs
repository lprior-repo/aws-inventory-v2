#[cfg(test)]
mod status;
#[cfg(test)]
mod search;
#[cfg(test)]
mod detail;

use crate::data::{Data, Facet, Row};
use crate::overview::model::overview_model;
use crate::table::rows_to_csv;
use crate::tags::counts as tag_counts;
use crate::worker::projection::{graph_from_edges, row_from_resource};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{EdgePageRequest, GraphNode, PageRequest, ResourceFilter};
use inventory_read::pg::{Database, Snapshot};
use sqlx::PgPool;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SEED: &str = include_str!("handtest/seed.sql");
const NOW_MS: i64 = 1_764_709_000_000;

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

    async fn rows(&mut self) -> Result<Vec<Row>, Box<dyn Error>> {
        let request = PageRequest {
            limit: 100,
            after: None,
        };
        let page = self
            .snapshot
            .page(&ResourceFilter::default(), request)
            .await?;
        assert_eq!(page.next, None);
        let rows = page.resources.iter().map(row_from_resource);
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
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

const FACETS: [(Facet, &str); 3] = [
    (
        Facet::Account,
        "SELECT account, count(*) FROM inventory.resources GROUP BY account",
    ),
    (
        Facet::Region,
        "SELECT region, count(*) FROM inventory.resources GROUP BY region",
    ),
    (
        Facet::Kind,
        "SELECT kind, count(*) FROM inventory.resources GROUP BY kind",
    ),
];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn overview_matches_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let counts = fixture.snapshot.counts().await?;
    let truth = fixture
        .count("SELECT count(*) FROM inventory.resources")
        .await?;
    assert_eq!(truth, 13);
    assert_eq!(counts.resources, truth);
    assert_eq!(
        counts.accounts,
        fixture
            .count("SELECT count(DISTINCT account) FROM inventory.resources")
            .await?
    );
    assert_eq!(
        counts.regions,
        fixture
            .count("SELECT count(DISTINCT region) FROM inventory.resources")
            .await?
    );
    let model = overview_model(&fixture.rows().await?, NOW_MS);
    assert_eq!(u64::try_from(model.total)?, truth);
    for (facet, sql) in FACETS {
        let shown = match facet {
            Facet::Account => &model.accounts,
            Facet::Region => &model.regions,
            Facet::Kind => &model.kinds,
        };
        let shown = shown
            .iter()
            .map(|(value, count)| Ok((value.clone(), u64::try_from(*count)?)))
            .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
        assert_eq!(shown, fixture.groups(sql).await?);
    }
    let untagged = fixture
        .count("SELECT count(*) FROM inventory.tag_observations o WHERE coverage='complete' AND NOT EXISTS (SELECT 1 FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(o.account,o.region,o.kind,o.id))")
        .await?;
    assert_eq!(u64::try_from(model.untagged)?, untagged);
    let unknown = fixture
        .count("SELECT count(*) FROM inventory.tag_observations WHERE coverage='unobserved'")
        .await?;
    assert_eq!(u64::try_from(model.unknown_tags)?, unknown);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn inventory_filters_and_export_match_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let rows = fixture.rows().await?;
    let mut data = Data::default();
    data.replace_page(rows.clone(), u64::try_from(rows.len())?, false);
    for (facet, sql) in FACETS {
        let truth = fixture.groups(sql).await?;
        let shown: BTreeSet<String> = data.options(facet).into_iter().collect();
        assert_eq!(shown, truth.keys().cloned().collect());
        for (value, count) in truth {
            assert_eq!(data.facet_count(facet, &value), Some(count), "{value}");
        }
    }
    let (csv, written) = rows_to_csv(rows.iter(), rows.len(), 1_000_000);
    assert_eq!(written, rows.len());
    let exported: BTreeSet<String> = csv
        .split("\r\n")
        .skip(1)
        .filter(|line| !line.is_empty())
        .map(|line| line.split(',').take(5).collect::<Vec<_>>().join(","))
        .collect();
    let truth: Vec<String> = sqlx::query_scalar(
        "SELECT concat_ws(',',name,id,kind,region,account) FROM inventory.resources",
    )
    .fetch_all(&fixture.pool)
    .await?;
    assert_eq!(exported, truth.into_iter().collect());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn tag_counts_match_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let rows = fixture.rows().await?;
    let shown = tag_counts(rows.iter())
        .map(|((key, value), count)| Ok((format!("{key}={value}"), u64::try_from(count)?)))
        .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
    let truth = fixture
        .groups("SELECT tag_key||'='||tag_value, count(*) FROM inventory.tags GROUP BY 1")
        .await?;
    assert_eq!(shown, truth);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn resource_map_matches_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let root = GraphNode {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Instance".to_owned(),
        id: "i-001".to_owned(),
    };
    let request = EdgePageRequest {
        limit: 100,
        after: None,
    };
    let page = fixture.snapshot.edges_page(&root, request).await?;
    let graph = graph_from_edges(&root, page.edges)?;
    let edges = fixture
        .count("SELECT count(*) FROM inventory.edges WHERE (from_account,from_id)=('111111111111','i-001') OR (to_account,to_id)=('111111111111','i-001')")
        .await?;
    assert_eq!(edges, 3);
    assert_eq!(u64::try_from(graph.edges.len())?, edges);
    let nodes = fixture
        .count("SELECT count(*) FROM (SELECT from_account,from_region,from_kind,from_id FROM inventory.edges WHERE (from_account,from_id)=('111111111111','i-001') OR (to_account,to_id)=('111111111111','i-001') UNION SELECT to_account,to_region,to_kind,to_id FROM inventory.edges WHERE (from_account,from_id)=('111111111111','i-001') OR (to_account,to_id)=('111111111111','i-001')) n")
        .await?;
    assert_eq!(u64::try_from(graph.nodes.len())?, nodes);
    Ok(())
}
