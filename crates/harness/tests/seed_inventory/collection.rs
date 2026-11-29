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
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::Duration,
};
use tokio::process::Command;

#[path = "outcomes.rs"]
mod outcomes;
#[path = "../support/sweep_exit.rs"]
mod sweep_exit;

pub(super) async fn compare(native: &NativeRuntime, oracles: &[ScenarioSeedOracle]) -> TestResult {
    oracle_evidence(oracles)?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = verify(native, &database, oracles).await;
    database.finish().await?;
    result
}

async fn verify(
    native: &NativeRuntime,
    database: &TestDatabase,
    oracles: &[ScenarioSeedOracle],
) -> TestResult {
    let mut command = collector(native, database.url())?;
    let output = tokio::time::timeout(Duration::from_secs(300), command.output()).await??;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    let missing = missing(&pool, oracles).await?;
    let outcomes = outcomes::violations(&pool).await?;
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
    Ok(())
}

fn collector(native: &NativeRuntime, database_url: &str) -> TestResult<Command> {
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
        .args(["--max-pages", "10000", "--concurrency", "4"]);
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
    let directory = PathBuf::from(directory);
    std::fs::create_dir_all(&directory)?;
    let resources: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(pool)
    .await?;
    let edges: Vec<(String, String, String, String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM inventory.edges ORDER BY 1,2,3,4,5,6,7,8,9,10",
        )
        .fetch_all(pool)
        .await?;
    let resources = resources
        .into_iter()
        .map(|(account, region, kind, id)| text_list([account, region, kind, id]))
        .collect();
    let edges = edges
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
        (Key::Name(String::from("resources")), Value::List(resources)),
        (Key::Name(String::from("edges")), Value::List(edges)),
    ])))?;
    std::fs::write(directory.join("store.record"), record.as_bytes())?;
    Ok(())
}

fn text_list<const N: usize>(values: [String; N]) -> Value {
    Value::List(values.into_iter().map(Value::Text).collect())
}

fn oracle_evidence(oracles: &[ScenarioSeedOracle]) -> TestResult {
    let Some(directory) = std::env::var_os("INVENTORY_SEED_ARTIFACT_DIR") else {
        return Ok(());
    };
    let directory = PathBuf::from(directory);
    std::fs::create_dir_all(&directory)?;
    let record = oracle_record(oracles)?;
    std::fs::write(directory.join("seed-oracle.record"), record.as_bytes())?;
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
