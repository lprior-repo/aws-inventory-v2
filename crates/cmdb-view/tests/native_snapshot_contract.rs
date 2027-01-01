#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/modeled_catalog.rs"]
mod modeled_catalog;
use modeled_catalog::{Model, modeled_catalog};
#[path = "database/tag_snapshot_contract.rs"]
mod tag_snapshot_contract;

use cmdb_view::Database;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        AccountId, Edge, EdgeSource, Kind, Observation, OperationId, Region, Relation, ResourceId,
        ResourceKey, ScopeKey, ServiceId,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::model::{EdgePageRequest, GraphEdge, GraphNode, PageRequest, ResourceFilter};
use std::{collections::BTreeMap, error::Error, sync::Arc, time::Duration};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
const ACCOUNT: &str = "111111111111";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::Example::Thing";

fn wire(fields: impl IntoIterator<Item = (u32, Value)>) -> TestResult<Value> {
    Ok(Value::Map(
        fields
            .into_iter()
            .map(|(id, value)| Ok((Key::Field(FieldId::new(id)?), value)))
            .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()?,
    ))
}

fn catalog() -> TestResult<Vec<u8>> {
    modeled_catalog(&Model {
        kind: KIND,
        region: REGION,
        table: "select",
        commit: "native-contract-fixture",
    })
}

async fn fixture() -> TestResult<(TestDatabase, PgStore, Database)> {
    let fixture = TestDatabase::create(&admin_url()?).await?;
    let bytes = catalog()?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(&bytes, runtime.schemas().to_vec())?;
    let store = PgStore::create(
        &DatabaseUrl::parse(fixture.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let database = Database::open(fixture.url()).await?;
    Ok((fixture, store, database))
}

fn key(account: &str, region: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(id)?,
    })
}

fn node(account: &str, region: &str, id: &str) -> GraphNode {
    GraphNode {
        account: account.into(),
        region: region.into(),
        kind: KIND.into(),
        id: id.into(),
    }
}

fn record(value: &str) -> TestResult<Record> {
    Record::encode(&wire([(1, Value::Text(value.into()))])?).map_err(Into::into)
}

fn expected_edge(account: &str, region: &str, from: &str, to: &str) -> GraphEdge {
    GraphEdge {
        from: node(account, region, from),
        to: node(account, region, to),
        relation: "references".into(),
        provenance: "model".into(),
    }
}

async fn commit(
    store: &PgStore,
    sweep: &str,
    location: (&str, &str),
    rows: &[(&str, &str)],
    links: &[(&str, &str)],
    at: i64,
) -> TestResult {
    let (account, region) = location;
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings")?,
        None,
    )?;
    let resolved_sweep = SweepId::new(sweep.into())?;
    let targets = links
        .iter()
        .map(|(_, to)| {
            rows.iter()
                .find(|(id, _)| id == to)
                .map(|(_, name)| Value::Text((*name).into()))
                .ok_or("edge target row missing")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bindings = Record::encode(&wire([(2, Value::List(targets))])?)?.into_bytes();
    store
        .seed_works(&[WorkSpec::new(
            resolved_sweep.clone(),
            scope,
            None,
            bindings,
        )?])
        .await?;
    let lease = store
        .claim(&resolved_sweep, at, 100)
        .await?
        .ok_or("missing fixture lease")?;
    let observations = rows
        .iter()
        .map(|(id, value)| {
            Ok(Observation::new(
                key(account, region, id)?,
                record(value)?,
                &Exclusions::none(),
                Some(Arc::from(*value)),
            )?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let edges = links
        .iter()
        .map(|(from, to)| {
            Ok(Edge {
                from: key(account, region, from)?,
                to: key(account, region, to)?,
                relation: Relation::parse("references")?,
                source: EdgeSource::Model,
            })
        })
        .collect::<TestResult<Vec<_>>>()?;
    store
        .commit_page(PageCommit {
            lease,
            observations,
            edges,
            unresolved: vec![],
            tags: vec![],
            next_token: None,
            continuation_digest: None,
            children: vec![],
            done: true,
            observed_at_ms: at,
        })
        .await?;
    Ok(())
}

fn page(limit: usize) -> PageRequest {
    PageRequest { limit, after: None }
}
fn edges(limit: usize) -> EdgePageRequest {
    EdgePageRequest { limit, after: None }
}
fn filter(account: &str, region: &str) -> ResourceFilter {
    ResourceFilter {
        account: Some(account.into()),
        region: Some(region.into()),
        kind: Some(KIND.into()),
        text: None,
        tag: None,
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_retained_session_when_writer_commits_then_table_detail_and_edges_keep_opening_state()
-> TestResult {
    tokio::time::timeout(Duration::from_secs(15), async {
        let (fixture, store, db) = fixture().await?;
        commit(
            &store,
            "initial",
            (ACCOUNT, REGION),
            &[
                ("root", "revision-one"),
                ("old", "old-target"),
                ("new", "new-target"),
            ],
            &[("root", "old")],
            100,
        )
        .await?;
        let mut retained = db.snapshot().await?;
        commit(
            &store,
            "update",
            (ACCOUNT, REGION),
            &[("root", "revision-two"), ("new", "new-target")],
            &[("root", "new")],
            200,
        )
        .await?;
        let table = retained.page(&filter(ACCOUNT, REGION), page(10)).await?;
        let neighborhood = retained
            .edges_page(&node(ACCOUNT, REGION, "root"), edges(10))
            .await?;
        let detail = retained
            .detail(&node(ACCOUNT, REGION, "root"))
            .await?
            .ok_or("old root missing")?;
        assert_eq!(table.total_matching, 3);
        assert_eq!(
            table
                .resources
                .iter()
                .map(|row| (row.key.id.as_str(), row.name.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                ("new", Some("new-target")),
                ("old", Some("old-target")),
                ("root", Some("revision-one"))
            ]
        );
        assert_eq!(detail.record, record("revision-one")?);
        assert_eq!(detail.key, key(ACCOUNT, REGION, "root")?);
        assert_eq!(
            detail.content_hash,
            detail.record.content_hash(&Exclusions::none())?
        );
        assert_eq!(neighborhood.total_matching, 1);
        assert_eq!(
            neighborhood.edges,
            vec![expected_edge(ACCOUNT, REGION, "root", "old")]
        );
        let fresh = db
            .detail(&node(ACCOUNT, REGION, "root"))
            .await?
            .ok_or("new root missing")?;
        assert_eq!(fresh.record, record("revision-two")?);
        assert_ne!(fresh.content_hash, detail.content_hash);
        assert_eq!(
            db.edges_page(&node(ACCOUNT, REGION, "root"), edges(10))
                .await?
                .edges,
            vec![expected_edge(ACCOUNT, REGION, "root", "new")]
        );
        retained.finish().await?;
        drop(db);
        store.close().await;
        fixture.finish().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_escaped_resource_ids_and_keyword_table_when_reading_then_filters_remain_literal()
-> TestResult {
    tokio::time::timeout(Duration::from_secs(15), async {
        let (fixture, store, db) = fixture().await?;
        let hostile = "root'\\%_`) OR 1=1 --";
        commit(
            &store,
            "hostile",
            (ACCOUNT, REGION),
            &[
                (hostile, "MiXeD%_needle"),
                ("ordinary", "mixedXXneedle"),
                ("leaf", "leaf"),
            ],
            &[(hostile, "leaf")],
            100,
        )
        .await?;
        let mut literal = filter(ACCOUNT, REGION);
        literal.text = Some("mixed%_NEEDLE".into());
        let found = db.page(&literal, page(10)).await?;
        let detail = db
            .detail(&node(ACCOUNT, REGION, hostile))
            .await?
            .ok_or("escaped identity missing")?;
        let neighborhood = db
            .edges_page(&node(ACCOUNT, REGION, hostile), edges(10))
            .await?;
        assert_eq!(found.total_matching, 1);
        assert_eq!(
            found
                .resources
                .iter()
                .map(|row| &row.key)
                .collect::<Vec<_>>(),
            vec![&key(ACCOUNT, REGION, hostile)?]
        );
        assert_eq!(detail.record, record("MiXeD%_needle")?);
        assert_eq!(neighborhood.total_matching, 1);
        assert_eq!(
            neighborhood.edges,
            vec![expected_edge(ACCOUNT, REGION, hostile, "leaf")]
        );
        literal.text = Some("' OR 1=1 --".into());
        assert_eq!(db.page(&literal, page(10)).await?.total_matching, 0);
        assert_eq!(db.counts().await?.resources, 3);
        drop(db);
        store.close().await;
        fixture.finish().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_shared_ids_in_three_scopes_when_reading_then_tables_details_and_edges_do_not_leak()
-> TestResult {
    tokio::time::timeout(Duration::from_secs(15), async {
        let (fixture, store, db) = fixture().await?;
        commit(
            &store,
            "east",
            (ACCOUNT, REGION),
            &[("shared", "east"), ("leaf", "east-leaf")],
            &[("shared", "leaf")],
            100,
        )
        .await?;
        commit(
            &store,
            "west",
            (ACCOUNT, "us-west-2"),
            &[("shared", "west"), ("leaf", "west-leaf")],
            &[("leaf", "shared")],
            200,
        )
        .await?;
        commit(
            &store,
            "other",
            ("222222222222", REGION),
            &[("shared", "other"), ("leaf", "other-leaf")],
            &[("shared", "leaf")],
            300,
        )
        .await?;
        let selected = node(ACCOUNT, "us-west-2", "shared");
        let table = db.page(&filter(ACCOUNT, "us-west-2"), page(10)).await?;
        let detail = db.detail(&selected).await?.ok_or("west resource missing")?;
        let neighborhood = db.edges_page(&selected, edges(10)).await?;
        assert_eq!(table.total_matching, 2);
        assert_eq!(
            table
                .resources
                .iter()
                .map(|row| row.key.clone())
                .collect::<Vec<_>>(),
            vec![
                key(ACCOUNT, "us-west-2", "leaf")?,
                key(ACCOUNT, "us-west-2", "shared")?
            ]
        );
        assert_eq!(detail.record, record("west")?);
        assert_eq!(neighborhood.total_matching, 1);
        assert_eq!(
            neighborhood.edges,
            vec![expected_edge(ACCOUNT, "us-west-2", "leaf", "shared")]
        );
        let absent_kind = GraphNode {
            kind: "AWS::Example::Other".into(),
            ..selected
        };
        assert_eq!(db.detail(&absent_kind).await?, None);
        assert_eq!(db.edges_page(&absent_kind, edges(10)).await?.edges, vec![]);
        let hostile_scope = ResourceFilter {
            account: Some("' OR 1=1 --".into()),
            ..ResourceFilter::default()
        };
        assert_eq!(db.page(&hostile_scope, page(10)).await?.resources, vec![]);
        drop(db);
        store.close().await;
        fixture.finish().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_unsorted_native_rows_when_limits_truncate_then_repeated_pages_have_exact_stable_prefixes()
-> TestResult {
    tokio::time::timeout(Duration::from_secs(15), async {
        let (fixture, store, db) = fixture().await?;
        commit(
            &store,
            "bounded",
            (ACCOUNT, REGION),
            &[("z", "z"), ("root", "root"), ("b", "b"), ("a", "a")],
            &[("root", "z"), ("root", "b"), ("root", "a")],
            100,
        )
        .await?;
        let mut retained = db.snapshot().await?;
        let first = retained.page(&ResourceFilter::default(), page(2)).await?;
        let repeated = retained.page(&ResourceFilter::default(), page(2)).await?;
        let first_edges = retained
            .edges_page(&node(ACCOUNT, REGION, "root"), edges(2))
            .await?;
        let repeated_edges = retained
            .edges_page(&node(ACCOUNT, REGION, "root"), edges(2))
            .await?;
        assert_eq!(first, repeated);
        assert_eq!(first.total_matching, 4);
        assert_eq!(
            first
                .resources
                .iter()
                .map(|row| row.key.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(
            first.next.as_ref().map(|cursor| (
                &*cursor.account,
                &*cursor.region,
                &*cursor.kind,
                &*cursor.id
            )),
            Some((ACCOUNT, REGION, KIND, "b"))
        );
        let tail = retained
            .page(
                &ResourceFilter::default(),
                PageRequest {
                    limit: 2,
                    after: first.next,
                },
            )
            .await?;
        assert_eq!(
            tail.resources
                .iter()
                .map(|row| row.key.id.as_str())
                .collect::<Vec<_>>(),
            vec!["root", "z"]
        );
        assert_eq!((tail.total_matching, tail.next), (4, None));
        assert_eq!(first_edges, repeated_edges);
        assert_eq!(first_edges.total_matching, 3);
        assert_eq!(
            first_edges.edges,
            vec![
                expected_edge(ACCOUNT, REGION, "root", "a"),
                expected_edge(ACCOUNT, REGION, "root", "b")
            ]
        );
        assert_eq!(
            first_edges.next.as_ref().map(|cursor| &cursor.edge),
            first_edges.edges.last()
        );
        let last = retained
            .edges_page(
                &node(ACCOUNT, REGION, "root"),
                EdgePageRequest {
                    limit: 2,
                    after: first_edges.next,
                },
            )
            .await?;
        assert_eq!(
            last.edges,
            vec![expected_edge(ACCOUNT, REGION, "root", "z")]
        );
        assert_eq!((last.total_matching, last.next), (3, None));
        retained.finish().await?;
        drop(db);
        store.close().await;
        fixture.finish().await?;
        Ok(())
    })
    .await?
}
