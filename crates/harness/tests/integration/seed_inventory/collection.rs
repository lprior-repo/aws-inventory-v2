use super::{
    REGION, TestResult,
    runtime::{self, NativeRuntime},
};
use inventory_core::inventory::{Edge, ResourceKey};
use inventory_core::record::{Key, Record, Value};
use inventory_harness::{
    inventory_seed::{ScenarioSeedOracle, SeedIdentityEvidence, SeedResourceIdentity},
    postgres::{TestDatabase, admin_url},
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{collections::BTreeMap, path::PathBuf, time::Duration};
use tokio::process::Command;

type EdgeRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

#[path = "outcomes.rs"]
mod outcomes;
#[path = "../support/sweep_exit.rs"]
mod sweep_exit;

pub(super) async fn compare(
    native: &NativeRuntime,
    oracles: &[ScenarioSeedOracle],
) -> TestResult<super::benchmark::Report> {
    oracle_evidence(oracles)?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = verify(native, &database, oracles).await;
    database.finish().await?;
    result
}

pub(super) async fn compare_writer_modes(
    native: &NativeRuntime,
    oracle: &ScenarioSeedOracle,
) -> TestResult {
    let database_admin = admin_url()?;
    let grouped = run_clean_writer_mode(native, &database_admin, oracle, false).await?;
    let direct = run_clean_writer_mode(native, &database_admin, oracle, true).await?;
    if grouped.exit_code != direct.exit_code {
        return Err(format!(
            "grouped writer exited {:?}, direct page commits exited {:?}",
            grouped.exit_code, direct.exit_code
        )
        .into());
    }
    if grouped.snapshot != direct.snapshot {
        return Err(format!(
            "writer modes produced different durable ECS results: grouped {:?}, direct {:?}",
            grouped.snapshot, direct.snapshot
        )
        .into());
    }
    Ok(())
}

async fn run_clean_writer_mode(
    native: &NativeRuntime,
    database_admin: &str,
    oracle: &ScenarioSeedOracle,
    direct_page_commits: bool,
) -> TestResult<WriterModeResult> {
    let database = TestDatabase::create(database_admin).await?;
    let result = run_writer_mode(native, &database, oracle, direct_page_commits).await;
    let cleanup = database.finish().await;
    match (result, cleanup) {
        (Ok(resolved_result), Ok(())) => Ok(resolved_result),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error.into()),
        (Err(error), Err(failed_cleanup)) => Err(format!(
            "writer mode failed: {error}; test database cleanup failed: {failed_cleanup}"
        )
        .into()),
    }
}

struct WriterModeResult {
    exit_code: Option<i32>,
    snapshot: DurableSnapshot,
}

type StoredEdge = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

#[derive(Debug, PartialEq, Eq)]
struct DurableSnapshot {
    resources: Vec<(String, String, String, String)>,
    edges: Vec<StoredEdge>,
    outcomes: Vec<(Vec<u8>, String)>,
}

async fn run_writer_mode(
    native: &NativeRuntime,
    database: &TestDatabase,
    oracle: &ScenarioSeedOracle,
    direct_page_commits: bool,
) -> TestResult<WriterModeResult> {
    let mut command = collector(native, database.url(), direct_page_commits, Some("ecs"))?;
    let output = tokio::time::timeout(Duration::from_secs(300), command.output()).await??;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    let missing = missing(&pool, std::slice::from_ref(oracle)).await?;
    let (_, violations) = outcomes::coverage(&pool).await?;
    let violation = sweep_exit::exit_violation(output.status.code(), &output.stdout)?;
    if violation.is_some() || !missing.is_empty() || !violations.is_empty() {
        pool.close().await;
        return Err(format!(
            "{} sweep exited {}; exit contract: {violation:?}; missing seeded identities/edges: {missing:?}; scope outcomes contradicting the probe report: {violations:?}; stdout: {}; stderr: {}",
            if direct_page_commits { "direct" } else { "grouped" },
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let snapshot = durable_snapshot(&pool).await?;
    pool.close().await;
    Ok(WriterModeResult {
        exit_code: output.status.code(),
        snapshot,
    })
}

async fn durable_snapshot(pool: &PgPool) -> TestResult<DurableSnapshot> {
    let resources = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(pool)
    .await?;
    let edges = sqlx::query_as(
        "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM inventory.edges ORDER BY 1,2,3,4,5,6,7,8,9,10",
    )
    .fetch_all(pool)
    .await?;
    let outcomes: Vec<(Vec<u8>, String)> =
        sqlx::query_as("SELECT scope_key,outcome FROM inventory.scope_outcomes ORDER BY scope_key")
            .fetch_all(pool)
            .await?;
    Ok(DurableSnapshot {
        resources,
        edges,
        outcomes,
    })
}

async fn verify(
    native: &NativeRuntime,
    database: &TestDatabase,
    oracles: &[ScenarioSeedOracle],
) -> TestResult<super::benchmark::Report> {
    let mut command = collector(native, database.url(), false, None)?;
    let started = std::time::Instant::now();
    let output = tokio::time::timeout(Duration::from_secs(300), command.output()).await??;
    let elapsed = started.elapsed();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    let missing = missing(&pool, oracles).await?;
    let (scope_outcomes, outcomes) = outcomes::coverage(&pool).await?;
    store_evidence(&pool).await?;
    pool.close().await;
    let violation = sweep_exit::exit_violation(output.status.code(), &output.stdout)?;
    if violation.is_some() || !missing.is_empty() || !outcomes.is_empty() {
        return Err(format!(
            "native sweep exited {}; exit contract: {violation:?}; missing seeded identities/edges: {missing:?}; scope outcomes contradicting the probe report: {outcomes:?}; stdout: {}; stderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let expected_resources = oracles.iter().map(|oracle| oracle.resources.len()).sum();
    let expected_edges = oracles.iter().map(|oracle| oracle.edges.len()).sum();
    Ok(super::benchmark::Report::new(
        elapsed,
        super::benchmark::BUDGET,
        oracles.len(),
        expected_resources,
        expected_edges,
        scope_outcomes,
        output.status.success(),
    ))
}

fn collector(
    native: &NativeRuntime,
    database_url: &str,
    direct_page_commits: bool,
    service: Option<&str>,
) -> TestResult<Command> {
    let binary = match std::env::var_os("INVENTORY_COLLECTOR_BINARY") {
        Some(path) => PathBuf::from(path),
        None => runtime::workspace().join("target/debug/aws-inventory"),
    };
    if !binary.is_file() {
        return Err("native collection requires an aws-feature collector binary".into());
    }
    let mut command = Command::new(binary);
    command
        .env_clear()
        .envs(native.emulator().environment())
        .env("INVENTORY_SWEEP_DATABASE", database_url)
        .kill_on_drop(true)
        .arg("sweep")
        .arg("--catalog")
        .arg(runtime::catalog_path())
        .args(["--region", REGION])
        .arg("--endpoint")
        .arg(native.emulator().endpoint())
        .arg("--ca-bundle")
        .arg(native.emulator().ca_bundle())
        .arg("--max-pages")
        .arg("10000");
    if direct_page_commits {
        command.arg("--direct-page-commits");
    }
    if let Some(present_service) = service {
        command.arg("--service").arg(present_service);
    }
    Ok(command)
}

async fn missing(pool: &PgPool, oracles: &[ScenarioSeedOracle]) -> TestResult<Vec<String>> {
    let mut missing = Vec::new();
    for oracle in oracles {
        for resource in &oracle.resources {
            if !resource_exists(pool, &resource.key).await? {
                missing.push(format!("resource {:?}", resource.key));
            }
        }
        for edge in &oracle.edges {
            if !edge_exists(pool, edge).await? {
                missing.push(format!("edge {edge:?}"));
            }
        }
    }
    Ok(missing)
}

async fn resource_exists(pool: &PgPool, key: &ResourceKey) -> TestResult<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.resources WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4",
    )
    .bind(key.account.as_str())
    .bind(key.region.as_str())
    .bind(key.kind.as_str())
    .bind(key.id.as_str())
    .fetch_one(pool)
    .await?;
    Ok(count == 1)
}

async fn edge_exists(pool: &PgPool, edge: &Edge) -> TestResult<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.edges WHERE from_account=$1 AND from_region=$2 AND from_kind=$3 AND from_id=$4 AND to_account=$5 AND to_region=$6 AND to_kind=$7 AND to_id=$8 AND relation=$9 AND source=$10",
    )
    .bind(edge.from.account.as_str())
    .bind(edge.from.region.as_str())
    .bind(edge.from.kind.as_str())
    .bind(edge.from.id.as_str())
    .bind(edge.to.account.as_str())
    .bind(edge.to.region.as_str())
    .bind(edge.to.kind.as_str())
    .bind(edge.to.id.as_str())
    .bind(edge.relation.as_str())
    .bind(edge.source.as_str())
    .fetch_one(pool)
    .await?;
    Ok(count == 1)
}

async fn store_evidence(pool: &PgPool) -> TestResult {
    let Some(directory) = std::env::var_os("INVENTORY_SEED_ARTIFACT_DIR") else {
        return Ok(());
    };
    let converted_directory = PathBuf::from(directory);
    std::fs::create_dir_all(&converted_directory)?;
    let resources: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(pool)
    .await?;
    let edges: Vec<EdgeRow> =
        sqlx::query_as(
            "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM inventory.edges ORDER BY 1,2,3,4,5,6,7,8,9,10",
        )
        .fetch_all(pool)
        .await?;
    let inner_resources = resources
        .into_iter()
        .map(|(account, region, kind, id)| text_list([account, region, kind, id]))
        .collect();
    let inner_edges = edges
        .into_iter()
        .map(|(fa, fr, fk, fi, ta, tr, tk, ti, relation, source)| {
            Value::List(vec![
                text_list([fa, fr, fk, fi]),
                text_list([ta, tr, tk, ti]),
                Value::Text(relation),
                Value::Text(source),
            ])
        })
        .collect();
    let record = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Name(String::from("format")), Value::Int(1)),
        (
            Key::Name(String::from("resources")),
            Value::List(inner_resources),
        ),
        (Key::Name(String::from("edges")), Value::List(inner_edges)),
    ])))?;
    std::fs::write(converted_directory.join("store.record"), record.as_bytes())?;
    Ok(())
}

fn text_list<const N: usize>(values: [String; N]) -> Value {
    Value::List(values.into_iter().map(Value::Text).collect())
}

fn oracle_evidence(oracles: &[ScenarioSeedOracle]) -> TestResult {
    let Some(directory) = std::env::var_os("INVENTORY_SEED_ARTIFACT_DIR") else {
        return Ok(());
    };
    let converted_directory = PathBuf::from(directory);
    std::fs::create_dir_all(&converted_directory)?;
    let record = oracle_record(oracles)?;
    std::fs::write(
        converted_directory.join("seed-oracle.record"),
        record.as_bytes(),
    )?;
    Ok(())
}

fn oracle_record(oracles: &[ScenarioSeedOracle]) -> TestResult<Record> {
    let resources = oracles
        .iter()
        .flat_map(|oracle| oracle.resources.iter())
        .map(resource_value)
        .collect();
    let edges = oracles
        .iter()
        .flat_map(|oracle| oracle.edges.iter())
        .map(|edge| {
            Value::List(vec![
                key_value(&edge.from),
                key_value(&edge.to),
                Value::Text(edge.relation.as_str().to_owned()),
                Value::Text(edge.source.as_str().to_owned()),
            ])
        })
        .collect();
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Name(String::from("format")), Value::Int(1)),
        (Key::Name(String::from("resources")), Value::List(resources)),
        (Key::Name(String::from("edges")), Value::List(edges)),
    ])))?)
}

fn resource_value(resource: &SeedResourceIdentity) -> Value {
    let evidence = match resource.evidence {
        SeedIdentityEvidence::Response => "response",
        SeedIdentityEvidence::Request => "request",
        SeedIdentityEvidence::ServiceCreated => "service-created",
    };
    Value::List(vec![
        key_value(&resource.key),
        Value::Text(evidence.to_owned()),
    ])
}

fn key_value(key: &ResourceKey) -> Value {
    Value::List(
        [
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ]
        .into_iter()
        .map(|value| Value::Text(value.to_owned()))
        .collect(),
    )
}
