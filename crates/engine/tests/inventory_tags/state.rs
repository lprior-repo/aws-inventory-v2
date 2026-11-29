use super::{PgStore, SweepId, TestResult, durable_snapshot, support};
use inventory_core::inventory::{Observation, ResourceKey, TagObservation};
use inventory_engine::inventory::{
    CommitResult, ProjectionSnapshotRead, ProjectionStore, ProjectionTag, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use sqlx::{PgPool, postgres::PgPoolOptions};

pub(super) async fn pool(database: &TestDatabase) -> TestResult<PgPool> {
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET search_path TO inventory")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(database.url())
        .await?)
}

pub(super) async fn commit_tags(
    store: &PgStore,
    sweep: &str,
    tags: Vec<TagObservation>,
    at: i64,
) -> TestResult<CommitResult> {
    let target = tags.first().ok_or("tag fetch needs a target")?.resource();
    store
        .seed_works(&[support::child_work(sweep, target)?])
        .await?;
    let lease = store
        .claim(&SweepId::new(sweep.to_owned())?, at.saturating_sub(1), 100)
        .await?
        .ok_or("tag fetch lease missing")?;
    let mut page = support::page(lease, vec![], true, None, at);
    page.tags = tags;
    Ok(store.commit_page(page).await?)
}

pub(super) async fn commit_resources(
    store: &PgStore,
    sweep: &str,
    observations: Vec<Observation>,
    tags: Vec<TagObservation>,
    at: i64,
) -> TestResult<CommitResult> {
    store
        .seed_works(&[support::work(sweep, "us-east-1")?])
        .await?;
    let lease = store
        .claim(&SweepId::new(sweep.to_owned())?, at.saturating_sub(1), 100)
        .await?
        .ok_or("resource lease missing")?;
    let mut page = support::page(lease, observations, true, None, at);
    page.tags = tags;
    Ok(store.commit_page(page).await?)
}

pub(super) async fn read_tags(
    store: &PgStore,
    key: &ResourceKey,
) -> TestResult<Vec<ProjectionTag>> {
    let mut view = store.begin_projection_snapshot().await?;
    let page = view.tags_for(key, None, 1000).await?;
    assert_eq!(page.next, None);
    view.finish().await?;
    Ok(page.tags)
}

pub(super) fn pair(key: &str, value: &str) -> ProjectionTag {
    ProjectionTag {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

pub(super) async fn database_state(pool: &PgPool) -> TestResult<durable_snapshot::DurableState> {
    durable_snapshot::read_durable_state(pool).await
}

pub(super) async fn resource_image(pool: &PgPool) -> TestResult<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT 'resource', to_jsonb(r)::text FROM resources AS r UNION ALL \
         SELECT 'typed', to_jsonb(r)::text FROM thing_table AS r ORDER BY 1,2",
    )
    .fetch_all(pool)
    .await?)
}

pub(super) async fn scoped_work(
    store: &PgStore,
    work: WorkSpec,
    at: i64,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    let sweep = work.sweep().clone();
    store.seed_works(&[work]).await?;
    Ok(store
        .claim(&sweep, at.saturating_sub(1), 100)
        .await?
        .ok_or("scoped lease missing")?)
}
