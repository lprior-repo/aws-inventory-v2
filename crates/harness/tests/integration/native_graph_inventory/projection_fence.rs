#[path = "projection_fence/proxy.rs"]
mod proxy;

use super::{
    InPhase, TestResult, collisions, compare, native::NativeGraph, recovery, routed::RoutedGraph,
    tags::tag_commit,
};
use cmdb_view::GraphConnection;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{ResourceKey, ScopeOutcome},
};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionError, ProjectionReport, ProjectionSnapshotRead,
    ProjectionStore, SweepId, WorkSpec, run_projection,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection, Row};
use std::{collections::BTreeSet, time::Duration};
use tokio::time::{Instant, sleep, timeout_at};

const OWNER: &str = "projection-fence-owner";
const DELIVERY_LOCK_CLASS: i32 = 14;
const DELIVERY_LOCK_OBJECT: i32 = 3;

struct Isolated {
    database: TestDatabase,
    store: PgStore,
    name: &'static str,
}

impl Isolated {
    fn url(&self) -> &str {
        self.database.url()
    }

    async fn finish(self, result: TestResult) -> TestResult {
        self.store.close().await;
        let dropped = self.database.finish().await;
        result?;
        dropped?;
        Ok(())
    }
}

pub(super) async fn assert_overlapping_delivery(
    database: &str,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(120))
        .ok_or("projection fence deadline overflow")?;
    fence_case(
        deadline,
        "replace tags",
        tag_replacement(database, native, target),
    )
    .await?;
    fence_case(
        deadline,
        "cancel tag replacement",
        cancelled_tag_replacement(database, native, target),
    )
    .await?;
    fence_case(
        deadline,
        "cancel claim",
        cancelled_claim(database, native, target),
    )
    .await?;
    fence_case(
        deadline,
        "cancel resurrection",
        cancelled_resurrection(database, native, target),
    )
    .await?;
    fence_case(
        deadline,
        "reject stale rebuild",
        stale_rebuild(database, native, target),
    )
    .await
}

async fn fence_case(
    deadline: Instant,
    phase: &'static str,
    case: impl Future<Output = TestResult>,
) -> TestResult {
    timeout_at(deadline, case)
        .await
        .in_phase(phase)?
        .in_phase(phase)
}

async fn tag_replacement(database: &str, native: &NativeGraph, target: &ResourceKey) -> TestResult {
    let fixture = isolated(database, native, target, "native_fence_tags").await?;
    let result = tag_replacement_case(&fixture, native, target).await;
    fixture.finish(result).await
}

async fn tag_replacement_case(
    fixture: &Isolated,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let (url, store, name) = (fixture.url(), &fixture.store, fixture.name);
    let second = open(url).await?;
    tag_commit::replace(
        store,
        target,
        vec![(OWNER, "alice")],
        "fence-alice",
        4_000_000_000_000,
    )
    .await?;
    let old = store.drain_projection(1000).await?;
    let (mut proxy, backend) = start_tag_barrier(native, name).await?;
    let mut first = Box::pin(run_projection(store, &backend, 1000));
    tokio::select! { result = &mut first => return Err(format!("P1 finished before barrier: {result:?}").into()), paused = proxy.paused() => paused.map_err(|error| error.to_string())? }
    let second_backend = inventory_graph::falkor::FalkorDb::connect(native.endpoint(), name)?;
    let same_handle = tokio::time::timeout(
        Duration::from_secs(2),
        run_projection(store, &second_backend, 1000),
    )
    .await?;
    assert!(matches!(same_handle, Err(ProjectionError::DeliveryBusy)));
    tag_commit::replace(
        &second,
        target,
        vec![(OWNER, "bob")],
        "fence-bob",
        4_000_000_000_001,
    )
    .await?;
    let latest = second.drain_projection(1000).await?;
    let [delivery] = latest.as_slice() else {
        return Err("expected one newer delivery".into());
    };
    let previous = old.first().ok_or("missing previous delivery")?;
    assert!(delivery.revision > previous.revision);
    assert!(matches!(
        run_projection(&second, &second_backend, 1000).await,
        Err(ProjectionError::DeliveryBusy)
    ));
    let (_, running) = proxy.resume().await.map_err(|error| error.to_string())?;
    let delivered = first.await?;
    running.close().await.map_err(|error| error.to_string())?;
    assert_eq!(delivered.acknowledged, 0);
    assert_eq!(delivered.pending, 1);
    assert_eq!(second.drain_projection(1000).await?, latest);
    let resolved_delivered = project(&second, native, name).await?;
    assert_eq!(resolved_delivered.acknowledged, 1);
    assert_eq!(resolved_delivered.pending, 0);
    assert_target(native, name, target, "bob").await?;
    assert_sets(url, &second, native, name).await
}

async fn cancelled_claim(database: &str, native: &NativeGraph, target: &ResourceKey) -> TestResult {
    let fixture = isolated(database, native, target, "native_fence_claim").await?;
    let result = cancelled_claim_case(&fixture, native, target).await;
    fixture.finish(result).await
}

async fn cancelled_claim_case(
    fixture: &Isolated,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let (url, store, name) = (fixture.url(), &fixture.store, fixture.name);
    tag_commit::replace(
        store,
        target,
        vec![(OWNER, "alice")],
        "fence-claim-alice",
        4_000_000_000_000,
    )
    .await?;
    let mut old_proxy = proxy::Proxy::start_claim(native.endpoint())
        .await
        .map_err(|error| error.to_string())?;
    let old_endpoint = old_proxy.endpoint.clone();
    let old_backend = RoutedGraph::connect(&old_endpoint, native.endpoint(), name)?;
    let mut old = Box::pin(run_projection(store, &old_backend, 1000));
    tokio::select! { result = &mut old => return Err(format!("A finished before claim barrier: {result:?}").into()), paused = old_proxy.paused() => paused.map_err(|error| error.to_string())? }
    drop(old);
    wait_for_release(url).await?;
    let second = open(url).await?;
    tag_commit::replace(
        &second,
        target,
        vec![(OWNER, "bob")],
        "fence-claim-bob",
        4_000_000_000_001,
    )
    .await?;
    let mut successor_proxy = proxy::Proxy::start(
        native.endpoint(),
        inventory_graph::cypher::diagnostics::TAG_MERGE,
    )
    .await
    .map_err(|error| error.to_string())?;
    let successor_endpoint = successor_proxy.endpoint.clone();
    let successor_backend = RoutedGraph::connect(&successor_endpoint, native.endpoint(), name)?;
    let mut successor = Box::pin(run_projection(&second, &successor_backend, 1000));
    tokio::select! { result = &mut successor => return Err(format!("B finished before tag barrier: {result:?}").into()), paused = successor_proxy.paused() => paused.map_err(|error| error.to_string())? }
    let (response, old_running) = old_proxy
        .resume()
        .await
        .map_err(|error| error.to_string())?;
    assert_eq!(
        response, b":0\r\n",
        "native compare/SET must reject A's delayed older generation without changing B's owner key"
    );
    old_running
        .close()
        .await
        .map_err(|error| error.to_string())?;
    let (_, running) = successor_proxy
        .resume()
        .await
        .map_err(|error| error.to_string())?;
    let delivered = successor.await?;
    running.close().await.map_err(|error| error.to_string())?;
    assert_eq!(delivered.acknowledged, 1);
    assert_eq!(delivered.pending, 0);
    assert_target(native, name, target, "bob").await?;
    assert_sets(url, &second, native, name).await
}

async fn cancelled_tag_replacement(
    database: &str,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let fixture = isolated(database, native, target, "native_fence_cancel_tags").await?;
    let result = cancelled_tag_replacement_case(&fixture, native, target).await;
    fixture.finish(result).await
}

async fn cancelled_tag_replacement_case(
    fixture: &Isolated,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let (url, store, name) = (fixture.url(), &fixture.store, fixture.name);
    tag_commit::replace(
        store,
        target,
        vec![(OWNER, "alice")],
        "fence-cancel-alice",
        4_000_000_000_000,
    )
    .await?;
    let old = store.drain_projection(1000).await?;
    let (mut proxy, backend) = start_tag_barrier(native, name).await?;
    let mut first = Box::pin(run_projection(store, &backend, 1000));
    tokio::select! { result = &mut first => return Err(format!("P1 finished before tag barrier: {result:?}").into()), paused = proxy.paused() => paused.map_err(|error| error.to_string())? }
    drop(first);
    wait_for_release(url).await?;
    let second = open(url).await?;
    tag_commit::replace(
        &second,
        target,
        vec![(OWNER, "bob")],
        "fence-cancel-bob",
        4_000_000_000_001,
    )
    .await?;
    let latest = second.drain_projection(1000).await?;
    let ([previous], [delivery]) = (old.as_slice(), latest.as_slice()) else {
        return Err("expected one previous and one newer delivery".into());
    };
    assert!(delivery.revision > previous.revision);
    let delivered = project(&second, native, name).await?;
    assert_eq!(delivered.acknowledged, 1);
    assert_eq!(delivered.pending, 0);
    assert_target(native, name, target, "bob").await?;
    let (response, running) = proxy.resume().await.map_err(|error| error.to_string())?;
    assert_eq!(
        response, b"*-1\r\n",
        "WATCH must reject a cancelled owner's late native tag transaction"
    );
    running.close().await.map_err(|error| error.to_string())?;
    assert_eq!(second.projection_state().await?.pending, 0);
    assert_target(native, name, target, "bob").await?;
    assert_sets(url, &second, native, name).await
}

async fn start_tag_barrier<'a>(
    native: &'a NativeGraph,
    name: &'a str,
) -> TestResult<(proxy::Proxy, RoutedGraph<'a>)> {
    let proxy = proxy::Proxy::start(
        native.endpoint(),
        inventory_graph::cypher::diagnostics::TAG_MERGE,
    )
    .await
    .map_err(|error| error.to_string())?;
    let backend = RoutedGraph::connect(&proxy.endpoint, native.endpoint(), name)?;
    Ok((proxy, backend))
}

async fn cancelled_resurrection(
    database: &str,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let fixture = isolated(database, native, target, "native_fence_delete").await?;
    let result = cancelled_resurrection_case(&fixture, native, target).await;
    fixture.finish(result).await
}

async fn cancelled_resurrection_case(
    fixture: &Isolated,
    native: &NativeGraph,
    target: &ResourceKey,
) -> TestResult {
    let (url, store, name) = (fixture.url(), &fixture.store, fixture.name);
    tag_commit::replace(
        store,
        target,
        vec![(OWNER, "alice")],
        "fence-delete-alice",
        4_000_000_000_000,
    )
    .await?;
    let mut proxy = proxy::Proxy::start(
        native.endpoint(),
        inventory_graph::cypher::diagnostics::NODE_MERGE,
    )
    .await
    .map_err(|error| error.to_string())?;
    let endpoint = proxy.endpoint.clone();
    let backend = RoutedGraph::connect(&endpoint, native.endpoint(), name)?;
    let mut first = Box::pin(run_projection(store, &backend, 1000));
    tokio::select! { result = &mut first => return Err(format!("P1 finished before barrier: {result:?}").into()), paused = proxy.paused() => paused.map_err(|error| error.to_string())? }
    delete_after_two_misses(store, target).await?;
    drop(first);
    wait_for_release(url).await?;
    let second = open(url).await?;
    let pending = second.drain_projection(1000).await?;
    assert!(
        pending
            .iter()
            .any(|entry| entry.deleted && entry.key.as_ref() == Some(target))
    );
    let delivered = project(&second, native, name).await?;
    assert_eq!(delivered.acknowledged, u64::try_from(pending.len())?);
    assert_eq!(delivered.pending, 0);
    let (response, running) = proxy.resume().await.map_err(|error| error.to_string())?;
    assert_eq!(
        response, b"*-1\r\n",
        "WATCH must reject the old native transaction after successor delivery"
    );
    running.close().await.map_err(|error| error.to_string())?;
    assert_eq!(second.projection_state().await?.pending, 0);
    let mut snapshot = second.begin_projection_snapshot().await?;
    assert!(snapshot.resource(target).await?.is_none());
    snapshot.finish().await?;
    assert_sets(url, &second, native, name).await
}

async fn stale_rebuild(database: &str, native: &NativeGraph, target: &ResourceKey) -> TestResult {
    let fixture = isolated(database, native, target, "native_fence_rebuild").await?;
    let result = stale_rebuild_case(&fixture, native).await;
    fixture.finish(result).await
}

async fn stale_rebuild_case(fixture: &Isolated, native: &NativeGraph) -> TestResult {
    let (url, store, name) = (fixture.url(), &fixture.store, fixture.name);
    recovery::request_rebuild(url).await?;
    let mut proxy = proxy::Proxy::start(
        native.endpoint(),
        inventory_graph::cypher::diagnostics::NODE_MERGE,
    )
    .await
    .map_err(|error| error.to_string())?;
    let endpoint = proxy.endpoint.clone();
    let backend = RoutedGraph::connect(&endpoint, native.endpoint(), name)?;
    let mut first = Box::pin(run_projection(store, &backend, 1000));
    tokio::select! { result = &mut first => return Err(format!("rebuild finished before barrier: {result:?}").into()), paused = proxy.paused() => paused.map_err(|error| error.to_string())? }
    advance_marker(url).await?;
    let second = open(url).await?;
    let latest = second.drain_projection(1000).await?;
    let second_backend = inventory_graph::falkor::FalkorDb::connect(native.endpoint(), name)?;
    assert!(matches!(
        run_projection(&second, &second_backend, 1000).await,
        Err(ProjectionError::DeliveryBusy)
    ));
    let (_, running) = proxy.resume().await.map_err(|error| error.to_string())?;
    let delivered = first.await?;
    running.close().await.map_err(|error| error.to_string())?;
    assert_eq!(delivered.acknowledged, 0);
    assert_eq!(delivered.pending, 1);
    assert_eq!(second.drain_projection(1000).await?, latest);
    let resolved_delivered = project(&second, native, name).await?;
    assert_eq!(resolved_delivered.acknowledged, 1);
    assert_eq!(resolved_delivered.pending, 0);
    assert_sets(url, &second, native, name).await
}

async fn isolated(
    source: &str,
    native: &NativeGraph,
    target: &ResourceKey,
    name: &'static str,
) -> TestResult<Isolated> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = database.url().to_owned();
    match seed_baseline(&url, source, native, target, name).await {
        Ok(store) => Ok(Isolated {
            database,
            store,
            name,
        }),
        Err(error) => {
            database.finish().await?;
            Err(error)
        }
    }
}

async fn seed_baseline(
    url: &str,
    source: &str,
    native: &NativeGraph,
    target: &ResourceKey,
    name: &str,
) -> TestResult<PgStore> {
    let store = collisions::create_store(url).await?;
    let tags = baseline_tags(source, target).await?;
    collisions::insert(
        &store,
        SweepId::new("fence-baseline".into())?,
        std::iter::once(Ok(target.clone())),
    )
    .await?;
    let inner_tags: Vec<(&str, &str)> = tags
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    tag_commit::replace(&store, target, inner_tags, "fence-baseline-tags", 1_000).await?;
    let seeded = project(&store, native, name).await?;
    assert_eq!(seeded.pending, 0);
    recovery::request_rebuild(url).await?;
    let delivered = project(&store, native, name).await?;
    assert_eq!(delivered.pending, 0);
    assert_eq!(
        delivered.acknowledged, 1,
        "real native query in MULTI must execute before acknowledgement"
    );
    Ok(store)
}

async fn baseline_tags(source: &str, target: &ResourceKey) -> TestResult<Vec<(String, String)>> {
    let mut connection = PgConnection::connect(source).await?;
    let tags = sqlx::query_as::<_, (String, String)>(
        "SELECT tag_key,tag_value FROM inventory.tags WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 ORDER BY tag_key",
    )
    .bind(target.account.as_str())
    .bind(target.region.as_str())
    .bind(target.kind.as_str())
    .bind(target.id.as_str())
    .fetch_all(&mut connection)
    .await?;
    connection.close().await?;
    Ok(tags)
}

async fn project(
    store: &PgStore,
    native: &NativeGraph,
    name: &str,
) -> TestResult<ProjectionReport> {
    let backend = inventory_graph::falkor::FalkorDb::connect(native.endpoint(), name)?;
    let report = run_projection(store, &backend, 1000).await?;
    assert!(
        !report.offline && !report.rebuild_incomplete,
        "native fence delivery incomplete: {report:?}"
    );
    Ok(report)
}

async fn open(url: &str) -> TestResult<PgStore> {
    let catalog_bytes = std::fs::read(super::runtime::catalog_path())?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    Ok(PgStore::open(
        &DatabaseUrl::parse(url)?,
        PgWriteConfig::default(),
        &catalog,
    )
    .await?)
}

async fn wait_for_release(url: &str) -> TestResult {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(30))
        .ok_or("delivery release deadline overflow")?;
    loop {
        let mut connection = PgConnection::connect(url).await?;
        let mut transaction = connection.begin().await?;
        let owned: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1,$2)")
            .bind(DELIVERY_LOCK_CLASS)
            .bind(DELIVERY_LOCK_OBJECT)
            .fetch_one(&mut *transaction)
            .await?;
        transaction.rollback().await?;
        connection.close().await?;
        if owned {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("projection delivery lock was not released".into());
        }
        sleep(Duration::from_millis(10)).await;
    }
}

async fn advance_marker(url: &str) -> TestResult {
    let mut connection = PgConnection::connect(url).await?;
    let mut transaction = connection.begin().await?;
    let changed = sqlx::query(
        "UPDATE inventory.projection_outbox SET revision=nextval('inventory.projection_revision_seq') WHERE full_rebuild",
    )
    .execute(&mut *transaction)
    .await?;
    assert_eq!(changed.rows_affected(), 1);
    transaction.commit().await?;
    connection.close().await?;
    Ok(())
}

async fn delete_after_two_misses(store: &PgStore, target: &ResourceKey) -> TestResult {
    let (scope, bindings) = tag_commit::fixture_work(target, None)?;
    for (sweep, at) in [
        ("fence-missing-one", 4_000_000_000_002),
        ("fence-missing-two", 4_000_000_000_003),
    ] {
        let resolved_sweep = SweepId::new(sweep.into())?;
        store
            .seed_works(&[WorkSpec::new(
                resolved_sweep.clone(),
                scope.clone(),
                None,
                bindings.as_bytes().to_vec(),
            )?])
            .await?;
        let lease = store
            .claim(&resolved_sweep, at - 1, 100)
            .await?
            .ok_or("missing deletion lease")?;
        store
            .finish_scope(lease, ScopeOutcome::Complete, at, None)
            .await?;
        let present = {
            let mut snapshot = store.begin_projection_snapshot().await?;
            let value = snapshot.resource(target).await?.is_some();
            snapshot.finish().await?;
            value
        };
        assert_eq!(present, resolved_sweep.as_str() == "fence-missing-one");
    }
    Ok(())
}

async fn assert_target(
    native: &NativeGraph,
    name: &str,
    target: &ResourceKey,
    owner: &str,
) -> TestResult {
    let reader = GraphConnection::connect(native.endpoint(), name)?;
    let affiliations = reader
        .tag_affiliations(&compare::node(target), 1000)
        .await?;
    assert!(!affiliations.truncated);
    let [affiliation] = affiliations.affiliations.as_slice() else {
        return Err("expected one tag affiliation".into());
    };
    assert_eq!(affiliation.provenance, "inventory.tags");
    assert_eq!(affiliation.tag.account, target.account.as_str());
    assert_eq!(affiliation.tag.region, target.region.as_str());
    assert_eq!(affiliation.tag.key, OWNER);
    assert_eq!(affiliation.tag.value, owner);
    Ok(())
}

async fn assert_sets(url: &str, store: &PgStore, native: &NativeGraph, name: &str) -> TestResult {
    let resources = {
        let mut snapshot = store.begin_projection_snapshot().await?;
        let value = snapshot.resources(None, 1000).await?;
        snapshot.finish().await?;
        value
    };
    assert!(resources.len() < 1000);
    let expected: BTreeSet<_> = resources
        .iter()
        .map(|resource| compare::key_fields(&resource.key))
        .collect();
    let actual = rows(
        native,
        name,
        inventory_graph::cypher::diagnostics::RESOURCE_IDENTITIES,
    )
    .await?;
    assert_eq!(
        actual.len(),
        expected.len(),
        "late stale upserts must not resurrect resources"
    );
    assert_eq!(actual.into_iter().collect::<BTreeSet<_>>(), expected);
    let mut connection = PgConnection::connect(url).await?;
    let (affiliations, vertices) = assert_tag_sets(&mut connection, native, name).await?;
    assert_topology(store, native, name, resources.len(), affiliations, vertices).await?;
    connection.close().await?;
    Ok(())
}

async fn assert_tag_sets(
    connection: &mut PgConnection,
    native: &NativeGraph,
    name: &str,
) -> TestResult<(usize, usize)> {
    let tags = sqlx::query("SELECT account,region,kind,id,tag_key,tag_value FROM inventory.tags")
        .fetch_all(connection)
        .await?;
    let expected = tags
        .into_iter()
        .map(|row| {
            Ok(vec![
                row.try_get::<String, _>(0)?,
                row.try_get(1)?,
                row.try_get(2)?,
                row.try_get(3)?,
                row.try_get(4)?,
                row.try_get(5)?,
                "inventory.tags".into(),
            ])
        })
        .collect::<Result<BTreeSet<_>, sqlx::Error>>()?;
    let vertices: BTreeSet<_> = expected
        .iter()
        .map(|row| {
            let [account, region, _, _, key, value, _] = row.as_slice() else {
                return Err("expected seven tag affiliation columns".into());
            };
            Ok(vec![
                account.clone(),
                region.clone(),
                key.clone(),
                value.clone(),
            ])
        })
        .collect::<TestResult<_>>()?;
    let actual = rows(
        native,
        name,
        inventory_graph::cypher::diagnostics::AFFILIATIONS,
    )
    .await?;
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.into_iter().collect::<BTreeSet<_>>(), expected);
    let resolved_actual =
        rows(native, name, inventory_graph::cypher::diagnostics::TAG_ROWS).await?;
    assert_eq!(
        resolved_actual.len(),
        vertices.len(),
        "no orphan or duplicate native tag vertices"
    );
    assert_eq!(
        resolved_actual.into_iter().collect::<BTreeSet<_>>(),
        vertices
    );
    Ok((expected.len(), vertices.len()))
}

async fn assert_topology(
    store: &PgStore,
    native: &NativeGraph,
    name: &str,
    resources: usize,
    affiliations: usize,
    vertices: usize,
) -> TestResult {
    let dependencies = {
        let mut snapshot = store.begin_projection_snapshot().await?;
        let value = snapshot.edges(None, 1000).await?;
        snapshot.finish().await?;
        value
    };
    assert_eq!(dependencies.next, None);
    let expected_edges: BTreeSet<_> = dependencies
        .edges
        .iter()
        .map(|edge| {
            compare::key_fields(&edge.from)
                .into_iter()
                .chain(compare::key_fields(&edge.to))
                .chain([
                    edge.relation.as_str().to_owned(),
                    edge.source.as_str().to_owned(),
                ])
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(expected_edges.len(), dependencies.edges.len());
    let actual = rows(
        native,
        name,
        inventory_graph::cypher::diagnostics::SOURCE_TARGET_EDGES,
    )
    .await?;
    assert_eq!(actual.len(), expected_edges.len());
    assert_eq!(actual.into_iter().collect::<BTreeSet<_>>(), expected_edges);
    let nodes = rows(
        native,
        name,
        inventory_graph::cypher::diagnostics::NODE_LABELS,
    )
    .await?;
    assert_eq!(nodes.len().checked_sub(vertices), Some(resources));
    assert!(
        nodes
            .iter()
            .all(|row| matches!(row.as_slice(), [label] if label == "Resource" || label == "Tag"))
    );
    let relationships = rows(
        native,
        name,
        inventory_graph::cypher::diagnostics::RELATION_TYPES,
    )
    .await?;
    assert_eq!(
        relationships.len(),
        affiliations
            .checked_add(dependencies.edges.len())
            .ok_or("native relationship count overflow")?
    );
    Ok(())
}

async fn rows(native: &NativeGraph, name: &str, query: &str) -> TestResult<Vec<Vec<String>>> {
    let client = redis::Client::open(native.endpoint())?;
    let mut connection = client.get_multiplexed_async_connection().await?;
    let value: redis::Value = redis::cmd("GRAPH.RO_QUERY")
        .arg(name)
        .arg(format!("{query} LIMIT 1001"))
        .query_async(&mut connection)
        .await?;
    let redis::Value::Array(parts) = value else {
        return Err("native response is not an array".into());
    };
    let Some(redis::Value::Array(rows)) = parts.get(1) else {
        return Err("native rows missing".into());
    };
    assert!(rows.len() <= 1000);
    rows.iter()
        .map(|row| {
            let redis::Value::Array(fields) = row else {
                return Err("native row is not an array".into());
            };
            fields
                .iter()
                .map(|field| match field {
                    redis::Value::BulkString(bytes) => Ok(String::from_utf8(bytes.clone())?),
                    redis::Value::SimpleString(simple_string_value) => {
                        Ok(simple_string_value.clone())
                    }
                    _ => Err(format!("native field is not text: {field:?}").into()),
                })
                .collect()
        })
        .collect()
}
