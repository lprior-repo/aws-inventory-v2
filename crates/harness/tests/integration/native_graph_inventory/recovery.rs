use super::{TestResult, native::NativeGraph, routed::RoutedGraph, runtime};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionAck, ProjectionError, ProjectionStore,
    StoreError, run_projection,
};
use sqlx::{Connection, PgConnection};

const INSTALL_ACK_FAILURE: &str = "CREATE FUNCTION inventory.native_ack_failure() RETURNS trigger LANGUAGE plpgsql AS $$BEGIN RAISE EXCEPTION 'owned-native-ack-failure'; END$$; CREATE TRIGGER native_ack_failure BEFORE DELETE ON inventory.projection_outbox FOR EACH ROW EXECUTE FUNCTION inventory.native_ack_failure();";
const REMOVE_ACK_FAILURE: &str = "DROP TRIGGER native_ack_failure ON inventory.projection_outbox; DROP FUNCTION inventory.native_ack_failure();";

async fn open(database: &str) -> TestResult<PgStore> {
    let catalog_bytes = std::fs::read(runtime::catalog_path())?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    Ok(PgStore::open(
        &DatabaseUrl::parse(database)?,
        PgWriteConfig::default(),
        &catalog,
    )
    .await?)
}

async fn run_sql(database: &str, statements: &'static str) -> TestResult {
    let mut connection = PgConnection::connect(database).await?;
    let result = sqlx::raw_sql(statements).execute(&mut connection).await;
    connection.close().await?;
    result?;
    Ok(())
}

pub(super) async fn request_rebuild(database: &str) -> TestResult {
    let store = open(database).await?;
    let result = rebuild(&store).await;
    store.close().await;
    result
}

async fn rebuild(store: &PgStore) -> TestResult {
    let state = store.projection_state().await?;
    assert_eq!(
        state.pending, 0,
        "rebuild fixture must not discard pending deliveries"
    );
    store.request_graph_rebuild().await?;
    Ok(())
}

pub(super) async fn deliver_without_ack(
    store: &PgStore,
    graph: &NativeGraph,
    database: &str,
) -> TestResult {
    run_sql(database, INSTALL_ACK_FAILURE).await?;
    let backend = inventory_graph::falkor::FalkorDb::connect(graph.endpoint(), graph.name())?;
    let delivered = run_projection(store, &backend, 1000).await;
    let cleanup = run_sql(database, REMOVE_ACK_FAILURE).await;
    cleanup?;
    match delivered {
        Err(ProjectionError::Store(StoreError::Postgres(sqlx::Error::Database(error)))) => {
            assert_eq!(error.message(), "owned-native-ack-failure");
        }
        other => {
            return Err(format!(
                "expected real delivery followed by PostgreSQL ack rejection, got {other:?}"
            )
            .into());
        }
    }
    assert_eq!(
        store.projection_state().await?.pending,
        1,
        "failed acknowledgement must preserve exact pending revision"
    );
    Ok(())
}

pub(super) async fn old_ack(
    store: &PgStore,
    resource: &inventory_core::inventory::ResourceKey,
) -> TestResult<ProjectionAck> {
    let pending = store.drain_projection(1000).await?;
    let [entry] = pending.as_slice() else {
        return Err("expected exactly one real tag delivery".into());
    };
    assert_eq!(entry.key.as_ref(), Some(resource));
    assert!(!entry.deleted && !entry.full_rebuild);
    Ok(ProjectionAck::new(resource.clone(), entry.revision)?)
}

pub(super) async fn assert_superseded(database: &str, old: ProjectionAck) -> TestResult {
    let reopened = open(database).await?;
    let result = superseded(&reopened, old).await;
    reopened.close().await;
    result
}

async fn superseded(reopened: &PgStore, old: ProjectionAck) -> TestResult {
    let before = reopened.drain_projection(1000).await?;
    let [latest] = before.as_slice() else {
        return Err("newer revision not retained after reopen".into());
    };
    assert_eq!(latest.key, old.key);
    assert!(
        latest.revision > old.revision,
        "replacement must supersede delivered revision"
    );
    assert_eq!(
        reopened.ack_projection(old).await?,
        0,
        "superseded acknowledgement must acknowledge zero rows"
    );
    assert_eq!(
        reopened.drain_projection(1000).await?,
        before,
        "stale ack must not delete newer pending delivery"
    );
    Ok(())
}

pub(super) async fn offline(store: &PgStore, database: &str, graph: &NativeGraph) -> TestResult {
    let before = store.drain_projection(1000).await?;
    assert!(
        !before.is_empty(),
        "offline test must contain real pending work"
    );
    let directory = tempfile::tempdir()?;
    let route = directory.path().join("unavailable.sock");
    assert!(
        !route.exists(),
        "outage route must not touch a running/shared service"
    );
    let endpoint = format!("redis+unix://{}", route.display());
    let backend = RoutedGraph::connect(&endpoint, graph.endpoint(), graph.name())?;
    let report = run_projection(store, &backend, 1000).await?;
    assert!(report.offline);
    assert_eq!(report.acknowledged, 0);
    assert_eq!(report.pending, u64::try_from(before.len())?);
    assert!(!report.rebuild_incomplete);
    let reopened = open(database).await?;
    let after = reopened.drain_projection(1000).await;
    reopened.close().await;
    assert_eq!(
        after?, before,
        "offline backlog must survive reopen unchanged"
    );
    Ok(())
}
