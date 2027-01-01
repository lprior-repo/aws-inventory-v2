#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

#[allow(dead_code)]
#[path = "../../../engine/tests/postgres_support/mod.rs"]
pub(crate) mod catalog;

use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ServiceId, Tag, TagCoverage, TagObservation,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;
use std::collections::BTreeMap;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub struct Item<'a> {
    pub id: &'a str,
    pub padding: usize,
    pub tags: Option<(TagCoverage, &'a [(&'a str, &'a str)])>,
}

#[must_use]
pub const fn plain(id: &str, padding: usize) -> Item<'_> {
    Item {
        id,
        padding,
        tags: Some((TagCoverage::Complete, &[])),
    }
}

#[must_use]
pub const fn bare(id: &str, padding: usize) -> Item<'_> {
    Item {
        id,
        padding,
        tags: None,
    }
}

#[must_use]
pub const fn tagged<'a>(
    id: &'a str,
    padding: usize,
    coverage: TagCoverage,
    pairs: &'a [(&'a str, &'a str)],
) -> Item<'a> {
    Item {
        id,
        padding,
        tags: Some((coverage, pairs)),
    }
}

pub struct Fixture {
    database: TestDatabase,
    pub store: PgStore,
    pub pool: PgPool,
}

impl Fixture {
    pub async fn empty() -> TestResult<Self> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let url = DatabaseUrl::parse(database.url())?;
        let (registry, _) = catalog::registry(2, None)?;
        let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
        let pool = PgPool::connect(database.url()).await?;
        Ok(Self {
            database,
            store,
            pool,
        })
    }

    pub fn url(&self) -> &str {
        self.database.url()
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        self.pool.close().await;
        self.database.finish().await?;
        Ok(())
    }

    pub async fn commit(
        &self,
        sweep: &str,
        account: &str,
        region: &str,
        kind: u32,
        items: &[Item<'_>],
        at: i64,
    ) -> TestResult {
        let scope = ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse(region)?,
            ServiceId::parse("example")?,
            OperationId::parse(&format!("ListThings{kind}"))?,
            None,
        )?;
        let owned_sweep = SweepId::new(sweep.to_owned())?;
        self.store
            .create_sweep_manifest(&owned_sweep, account)
            .await?;
        self.store
            .seed_works(&[WorkSpec::new(owned_sweep.clone(), scope, None, Vec::new())?])
            .await?;
        let lease = self
            .store
            .claim(&owned_sweep, at, 10_000)
            .await?
            .ok_or("missing fixture lease")?;
        let mut observations = Vec::with_capacity(items.len());
        let mut tags = Vec::new();
        for item in items {
            let resource = key(account, region, kind, item.id)?;
            observations.push(Observation::new(
                resource.clone(),
                record_with_padding(item.id, at, item.padding)?,
                &Exclusions::none(),
                None,
            )?);
            if let Some((coverage, pairs)) = item.tags {
                let inner_pairs = pairs
                    .iter()
                    .map(|(key, value)| Tag::new(*key, *value))
                    .collect::<Result<Vec<_>, _>>()?;
                tags.push(TagObservation::new(resource, coverage, inner_pairs)?);
            }
        }
        self.store
            .commit_page(PageCommit {
                lease,
                observations,
                edges: Vec::new(),
                unresolved: Vec::new(),
                tags,
                next_token: None,
                continuation_digest: None,
                children: Vec::new(),
                done: true,
                observed_at_ms: at,
            })
            .await?;
        Ok(())
    }
}

pub fn key(account: &str, region: &str, kind: u32, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(&format!("AWS::Example::Kind{kind}"))?,
        id: ResourceId::parse(id)?,
    })
}

pub fn record_with_padding(id: &str, at: i64, padding: usize) -> TestResult<Record> {
    let fields = [
        (2, Value::Int(at)),
        (4, Value::Text(id.to_owned())),
        (10, Value::Text("x".repeat(padding))),
    ]
    .into_iter()
    .map(|(item_id, value)| Ok((Key::Field(FieldId::new(item_id)?), value)))
    .collect::<TestResult<BTreeMap<_, _>>>()?;
    Ok(Record::encode(&Value::Map(fields))?)
}
