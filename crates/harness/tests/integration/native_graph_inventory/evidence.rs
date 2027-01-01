use super::{
    TestResult,
    compare::{self, Expected},
    native::{NativeGraph, collector_process},
    runtime::NativeRuntime,
};
use inventory_core::record::{Key, Record, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

pub(super) async fn retain(
    database: &str,
    native: &NativeRuntime,
    expected: &Expected,
    graph: &NativeGraph,
) -> TestResult {
    let Some(root) = std::env::var_os("INVENTORY_NATIVE_GRAPH_ARTIFACT_DIR") else {
        return Ok(());
    };
    let converted_root = PathBuf::from(root);
    tokio::fs::create_dir_all(&converted_root).await?;
    let owned = tempfile::Builder::new()
        .prefix("native-graph-")
        .tempdir_in(&converted_root)?;
    let output = owned.path().join("inventory.pgdump");
    retain_database(database, &output, owned.path()).await?;
    let resources = expected
        .resources
        .iter()
        .map(|key| strings(compare::key_fields(key)))
        .collect();
    let edges = expected.edges.iter().cloned().map(strings).collect();
    let nodes = graph
        .rows(inventory_graph::cypher::diagnostics::NODE_HASHES)
        .await?;
    let native_edges = graph
        .rows(inventory_graph::cypher::diagnostics::RESOURCE_EDGES)
        .await?;
    let tags = graph
        .rows(inventory_graph::cypher::diagnostics::SCOPED_AFFILIATIONS)
        .await?;
    let record = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Name("format".into()), Value::Int(1)),
        (
            Key::Name("expected_resources".into()),
            Value::List(resources),
        ),
        (Key::Name("expected_edges".into()), Value::List(edges)),
        (
            Key::Name("expected_safe_fields".into()),
            Value::List(
                expected
                    .safe_records
                    .iter()
                    .map(|(key, fields)| {
                        Value::Map(BTreeMap::from([
                            (
                                Key::Name("resource_key".into()),
                                strings(compare::key_fields(key)),
                            ),
                            (
                                Key::Name("fields".into()),
                                Value::Map(
                                    fields
                                        .iter()
                                        .map(|(name, value)| {
                                            (Key::Name(name.clone()), value.clone())
                                        })
                                        .collect(),
                                ),
                            ),
                        ]))
                    })
                    .collect(),
            ),
        ),
        (
            Key::Name("native_resources".into()),
            Value::List(nodes.into_iter().map(strings).collect()),
        ),
        (
            Key::Name("native_edges".into()),
            Value::List(native_edges.into_iter().map(strings).collect()),
        ),
        (
            Key::Name("native_tag_affiliations".into()),
            Value::List(tags.into_iter().map(strings).collect()),
        ),
    ])))?;
    tokio::fs::write(
        owned.path().join("native-evidence.record"),
        record.as_bytes(),
    )
    .await?;
    for name in [
        "collector-initial.stdout",
        "collector-initial.stderr",
        "collector-updated.stdout",
        "collector-updated.stderr",
        "collector-miss-one.stdout",
        "collector-miss-one.stderr",
        "collector-denied-between-misses.stdout",
        "collector-denied-between-misses.stderr",
        "collector-miss-two.stdout",
        "collector-miss-two.stderr",
        "falkor.log",
    ] {
        tokio::fs::copy(native.work().join(name), owned.path().join(name)).await?;
    }
    let retained = owned.keep();
    eprintln!(
        "native graph evidence retained at {}; PostgreSQL fixture dump: {}",
        retained.display(),
        output.display()
    );
    Ok(())
}

async fn retain_database(database: &str, output: &Path, directory: &Path) -> TestResult {
    let mut command = Command::new("pg_dump");
    command
        .args(["--dbname", database, "--no-password", "--format=custom"])
        .args(["--schema=inventory", "--no-owner", "--no-acl", "--file"])
        .arg(output);
    let result = collector_process::run(
        &mut command,
        &directory.join("pg_dump.stdout"),
        &directory.join("pg_dump.stderr"),
        Duration::from_secs(30),
    )
    .await?;
    if !result.status.success() {
        return Err(format!(
            "pg_dump exited {}; stderr: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

fn strings(values: Vec<String>) -> Value {
    Value::List(values.into_iter().map(Value::Text).collect())
}
