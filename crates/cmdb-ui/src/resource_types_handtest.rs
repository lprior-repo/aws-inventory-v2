use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{EdgePageRequest, GraphNode, PageRequest, ResourceFilter};
use inventory_read::pg::{Database, Snapshot};
use inventory_relationships::schema::fold_ontology;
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
async fn resource_types_kinds_match_the_database() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::open().await?;
    let page = fixture
        .snapshot
        .page(
            &ResourceFilter::default(),
            PageRequest { limit: 100, after: None },
        )
        .await?;
    let kind_counts: Vec<(String, usize)> = page
        .resources
        .iter()
        .fold(BTreeMap::new(), |mut acc, resource| {
            *acc.entry(resource.key.kind.as_str().to_owned()).or_default() += 1;
            acc
        })
        .into_iter()
        .collect();
    let root = GraphNode {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Instance".to_owned(),
        id: "i-001".to_owned(),
    };
    let edges = fixture
        .snapshot
        .edges_page(
            &root,
            EdgePageRequest { limit: 100, after: None },
        )
        .await?;
    let model = fold_ontology(
        edges
            .edges
            .iter()
            .map(|edge| {
                (
                    edge.from.kind.as_str().to_owned(),
                    edge.relation.clone(),
                    edge.to.kind.as_str().to_owned(),
                    edge.provenance.clone(),
                )
            }),
        &kind_counts,
        200_000,
    );
    let shown: BTreeMap<String, u64> = model
        .kinds
        .iter()
        .map(|node| (node.kind.clone(), u64::try_from(node.resources)?))
        .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
    assert_eq!(
        shown,
        fixture
            .groups("SELECT kind, count(*) FROM inventory.resources GROUP BY kind")
            .await?
    );
    assert_eq!(
        u64::try_from(model.edges_scanned)?,
        fixture
            .count("SELECT count(*) FROM inventory.edges WHERE (from_account,from_id)=('111111111111','i-001') OR (to_account,to_id)=('111111111111','i-001')")
            .await?
    );
    let relations: BTreeMap<String, u64> = model
        .relations
        .iter()
        .map(|relation| {
            (
                format!(
                    "{}|{}|{}",
                    relation.from_kind, relation.relation, relation.to_kind
                ),
                u64::try_from(relation.count)?,
            )
        })
        .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
    assert_eq!(
        relations,
        fixture
            .groups("SELECT from_kind||'|'||relation||'|'||to_kind, count(*) FROM inventory.edges WHERE (from_account,from_id)=('111111111111','i-001') OR (to_account,to_id)=('111111111111','i-001') GROUP BY 1")
            .await?
    );
    Ok(())
}
