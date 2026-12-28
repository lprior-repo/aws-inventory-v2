use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionStore, SchemaRegistry,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::path::Path;
use std::process::Command;

#[test]
fn rebuild_graph_rejects_existing_file_without_changing_it() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let database = directory.path().join("inventory.db");
    let existing = b"Existing inventory must not be touched";
    std::fs::write(&database, existing)?;
    let output = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["rebuild-graph", "--database"])
        .arg(&database)
        .args([
            "--graph-url",
            "not-a-graph-url",
            "--graph-name",
            "inventory",
        ])
        .output()?;
    anyhow::ensure!(!output.status.success(), "rebuild unexpectedly succeeded");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    anyhow::ensure!(text.contains("invalid PostgreSQL database URL"), "{text}");
    anyhow::ensure!(
        std::fs::read(database)? == existing,
        "existing database file changed"
    );
    Ok(())
}

#[test]
fn rebuild_graph_reads_connection_strings_from_the_environment() -> anyhow::Result<()> {
    let env_set = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["rebuild-graph", "--graph-name", "inventory"])
        .env("INVENTORY_REBUILD_DATABASE", "not-a-database-url")
        .env("INVENTORY_REBUILD_GRAPH_URL", "not-a-graph-url")
        .output()?;
    anyhow::ensure!(!env_set.status.success(), "rebuild unexpectedly succeeded");
    let env_text = format!(
        "{}{}",
        String::from_utf8_lossy(&env_set.stdout),
        String::from_utf8_lossy(&env_set.stderr)
    );
    anyhow::ensure!(
        env_text.contains("invalid PostgreSQL database URL"),
        "env values were not used: {env_text}"
    );
    let env_unset = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["rebuild-graph", "--graph-name", "inventory"])
        .env_remove("INVENTORY_REBUILD_DATABASE")
        .env_remove("INVENTORY_REBUILD_GRAPH_URL")
        .output()?;
    anyhow::ensure!(
        !env_unset.status.success(),
        "rebuild unexpectedly succeeded"
    );
    let unset_text = format!(
        "{}{}",
        String::from_utf8_lossy(&env_unset.stdout),
        String::from_utf8_lossy(&env_unset.stderr)
    );
    anyhow::ensure!(
        unset_text.contains("required arguments were not provided"),
        "missing-argument error absent: {unset_text}"
    );
    let graph_only = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["rebuild-graph", "--graph-name", "inventory"])
        .env_remove("INVENTORY_REBUILD_DATABASE")
        .env("INVENTORY_REBUILD_GRAPH_URL", "redis://graph.example:6379")
        .output()?;
    anyhow::ensure!(
        !graph_only.status.success(),
        "rebuild unexpectedly succeeded"
    );
    let graph_text = format!(
        "{}{}",
        String::from_utf8_lossy(&graph_only.stdout),
        String::from_utf8_lossy(&graph_only.stderr)
    );
    anyhow::ensure!(
        graph_text.contains("required arguments were not provided"),
        "missing-argument error absent: {graph_text}"
    );
    let missing = graph_text
        .split("were not provided:")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .unwrap_or_default();
    anyhow::ensure!(
        missing.contains("--database") && !missing.contains("--graph-url"),
        "graph env binding was not consumed: {graph_text}"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the locally generated catalog"]
async fn rebuild_graph_preserves_the_postgres_rebuild_marker_when_graph_is_offline()
-> anyhow::Result<()> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = offline_rebuild(database.url()).await;
    database.finish().await?;
    result
}

async fn offline_rebuild(database: &str) -> anyhow::Result<()> {
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/aws-api.catalog");
    let bytes = std::fs::read(&catalog)?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(&bytes, runtime.schemas().to_vec())?;
    let config = PgWriteConfig::default();
    let store = PgStore::create(&DatabaseUrl::parse(database)?, registry, config).await?;
    anyhow::ensure!(
        store.projection_state().await?.pending == 0,
        "unexpected pending projection work"
    );

    let result = async {
        let directory = tempfile::tempdir()?;
        let graph_url = if cfg!(unix) {
            format!(
                "redis+unix://{}",
                directory.path().join("unused.sock").display()
            )
        } else {
            "redis://127.0.0.1:1".to_owned()
        };
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .args(["rebuild-graph", "--database", database, "--catalog"])
            .arg(catalog)
            .args(["--graph-url", &graph_url, "--graph-name", "inventory"])
            .output()
            .await?;
        anyhow::ensure!(
            !output.status.success(),
            "offline graph rebuild unexpectedly succeeded"
        );
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::ensure!(error.contains("FalkorDB is offline"), "{error}");
        let pending = store.drain_projection(2).await?;
        anyhow::ensure!(
            matches!(pending.as_slice(), [marker] if marker.full_rebuild && marker.key.is_none())
        );
        Ok(())
    }
    .await;
    store.close().await;
    result
}
