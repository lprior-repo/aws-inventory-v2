mod side_effects;

use super::{ACCOUNT, REGION, TestResult, collect, peer};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, StoreError};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{
    Connection,
    postgres::{PgConnectOptions, PgConnection},
};
use std::{net::IpAddr, time::Duration};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires a loopback PostgreSQL 18+ INVENTORY_POSTGRES_URL"]
async fn memory_shadow_rolls_back_on_completion_error_then_publishes_exact_inventory() -> TestResult
{
    let admin = loopback_admin()?;
    let (_, rejected, registry) = collect(peer::Mode::Normal, false, 1).await?;
    let (_, outbox_rejected, _) = collect(peer::Mode::Normal, false, 1).await?;
    let (_, trace, _) = collect(peer::Mode::Normal, false, 1).await?;
    let database = TestDatabase::create(&admin).await?;
    let result = tokio::time::timeout(
        Duration::from_secs(30),
        verify(&database, registry, rejected, outbox_rejected, trace),
    )
    .await;
    let cleanup = database.finish().await;
    result??;
    cleanup?;
    Ok(())
}

async fn verify(
    database: &TestDatabase,
    registry: super::SchemaRegistry,
    rejected: super::MemoryTrace,
    outbox_rejected: super::MemoryTrace,
    trace: super::MemoryTrace,
) -> TestResult {
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let result = verify_publication(database.url(), &store, rejected, outbox_rejected, trace).await;
    store.close().await;
    result
}

async fn verify_publication(
    url: &str,
    store: &PgStore,
    rejected: super::MemoryTrace,
    outbox_rejected: super::MemoryTrace,
    trace: super::MemoryTrace,
) -> TestResult {
    let mut ddl = PgConnection::connect(url).await?;
    sqlx::query(
        "ALTER TABLE inventory.sweeps ADD CONSTRAINT reject_completed_shadow CHECK (completed = 0)",
    )
    .execute(&mut ddl)
    .await?;
    let error = match store.publish_memory_shadow(rejected).await {
        Err(StoreError::Postgres(sqlx::Error::Database(error))) => error,
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("publication should fail when recording completion".into()),
    };
    assert_eq!(error.code().as_deref(), Some("23514"));
    assert_eq!(error.constraint(), Some("reject_completed_shadow"));

    assert_no_publication(url).await?;
    sqlx::query("ALTER TABLE inventory.sweeps DROP CONSTRAINT reject_completed_shadow")
        .execute(&mut ddl)
        .await?;

    sqlx::query(
        "ALTER TABLE inventory.projection_outbox ADD CONSTRAINT reject_shadow_outbox CHECK (revision < 1)",
    )
    .execute(&mut ddl)
    .await?;
    let completed_error = match store.publish_memory_shadow(outbox_rejected).await {
        Err(StoreError::Postgres(sqlx::Error::Database(database_error))) => database_error,
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("publication should fail during outbox flush".into()),
    };
    assert_eq!(completed_error.code().as_deref(), Some("23514"));
    assert_eq!(completed_error.constraint(), Some("reject_shadow_outbox"));
    assert_no_publication(url).await?;
    sqlx::query("ALTER TABLE inventory.projection_outbox DROP CONSTRAINT reject_shadow_outbox")
        .execute(&mut ddl)
        .await?;
    ddl.close().await?;

    let sweep_id = trace.sweep().as_str().to_owned();
    let stats = store.publish_memory_shadow(trace).await?;
    assert_eq!(stats.resources_inserted, 2);
    let mut reader = PgConnection::connect(url).await?;
    let markers: Vec<(String, String, bool)> =
        sqlx::query_as("SELECT sweep_id, account, completed = 1 FROM inventory.sweeps")
            .fetch_all(&mut reader)
            .await?;
    assert_eq!(markers, [(sweep_id.clone(), ACCOUNT.to_owned(), true)]);

    let ids: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT r.account, r.region, r.id, rs.observed_sweep \
         FROM inventory.resources r LEFT JOIN inventory.resource_scopes rs \
         USING (account, region, kind, id) ORDER BY r.id",
    )
    .fetch_all(&mut reader)
    .await?;
    let inner_ids: Vec<_> = ids
        .iter()
        .map(|(account, region, id, sweep)| {
            (
                account.as_str(),
                region.as_str(),
                id.as_str(),
                sweep.as_str(),
            )
        })
        .collect();
    assert_eq!(
        inner_ids,
        [
            (
                ACCOUNT,
                REGION,
                "arn:aws:sqs:us-east-1:123456789012:queue-one",
                sweep_id.as_str(),
            ),
            (
                ACCOUNT,
                REGION,
                "arn:aws:sqs:us-east-1:123456789012:queue-two",
                sweep_id.as_str(),
            ),
        ],
    );
    reader.close().await?;
    Ok(())
}

fn loopback_admin() -> TestResult<String> {
    let admin = admin_url()?;
    let options: PgConnectOptions = admin.parse()?;
    let host = options.get_host();
    if options.get_socket().is_some()
        || !(host == "localhost" || host.parse::<IpAddr>().is_ok_and(|addr| addr.is_loopback()))
    {
        return Err("shadow integration test requires a loopback PostgreSQL URL".into());
    }
    Ok(admin)
}

async fn assert_no_publication(url: &str) -> TestResult {
    let mut reader = PgConnection::connect(url).await?;
    let counts: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps),
                (SELECT count(*) FROM inventory.resources),
                (SELECT count(*) FROM inventory.resource_scopes),
                (SELECT count(*) FROM inventory.scope_outcomes),
                (SELECT count(*) FROM inventory.work_queue),
                (SELECT count(*) FROM inventory.projection_outbox)",
    )
    .fetch_one(&mut reader)
    .await?;
    assert_eq!(counts, (0, 0, 0, 0, 0, 0));
    reader.close().await?;
    Ok(())
}
