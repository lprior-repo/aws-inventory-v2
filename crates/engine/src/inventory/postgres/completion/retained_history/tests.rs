use super::*;
use crate::inventory::{
    CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepPartition,
    SweepPlan, SweepSelection, SweepSelectionMode,
};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_harness::postgres::{TestDatabase, admin_url};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn full_plan(account: &AccountId, digest: [u8; 32]) -> TestResult<SweepPlan> {
    let root = ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    Ok(SweepPlan::new(selection, digest, [&root])?)
}

fn selected_plan(account: &AccountId, digest: [u8; 32]) -> TestResult<SweepPlan> {
    let root = ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &["ec2".to_owned()],
    )?;
    Ok(SweepPlan::new(selection, digest, [&root])?)
}

async fn store() -> TestResult<(TestDatabase, PgStore)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let catalog_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/aws-api.catalog");
    let catalog_bytes = std::fs::read(catalog_path)?;
    let catalog = CompleteCatalog::from_bytes(&catalog_bytes)?;
    let registry = SchemaRegistry::from_complete(&catalog)?;
    let store = PgStore::create_fresh(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    Ok((database, store))
}

async fn sequence(store: &PgStore, sweep: &SweepId) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT sequence FROM inventory.retained_sweeps WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?)
}

async fn add_terminal_root(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    root: &[u8],
    outcome: Option<&str>,
) -> TestResult {
    sqlx::query(
        "INSERT INTO inventory.work_queue( \
            sweep_id,scope_key,bindings,context,state,generation,authority_generation, \
            authority_complete,last_complete,lease_until,planned_root_scope_key,admitted_by_scope) \
         VALUES($1,$2,'','',2,1,1,1,1,0,$2,$2)",
    )
    .bind(sweep.as_str())
    .bind(root)
    .execute(&mut **tx)
    .await?;
    if let Some(outcome) = outcome {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
             VALUES($1,$2,$3,1)",
        )
        .bind(sweep.as_str())
        .bind(root)
        .bind(outcome)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query("UPDATE inventory.sweeps SET completed=1,ended_at=1 WHERE sweep_id=$1")
        .bind(sweep.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn terminal_status(store: &PgStore, sweep: &SweepId) -> TestResult<String> {
    Ok(sqlx::query_scalar(
        "SELECT status FROM inventory.retained_sweeps WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn concurrent_starts_are_ordered_and_replays_keep_one_sequence() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let plan = full_plan(&account, *store.registry().digest())?;
    let first = SweepId::new("history-first".to_owned())?;
    let second = SweepId::new("history-second".to_owned())?;
    let (left, right) = tokio::join!(
        store.create_sweep_manifest_with_plan(&first, &account, &plan),
        store.create_sweep_manifest_with_plan(&second, &account, &plan),
    );
    left?;
    right?;
    store
        .create_sweep_manifest_with_plan(&first, &account, &plan)
        .await?;
    let mut sequences = [sequence(&store, &first).await?, sequence(&store, &second).await?];
    sequences.sort_unstable();
    assert_eq!(sequences, [1, 2]);
    let roots: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT root_scope_key FROM inventory.retained_sweep_roots \
         WHERE sweep_id=$1 ORDER BY root_scope_key",
    )
    .bind(first.as_str())
    .fetch_all(&store.pool)
    .await?;
    assert_eq!(roots, plan.encoded_scopes());
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn failed_root_persistence_rolls_back_manifest_and_lineage_sequence() -> TestResult {
    let (database, store) = store().await?;
    sqlx::raw_sql(
        "CREATE FUNCTION inventory.reject_retained_root() RETURNS trigger \
         LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'retained root rejected'; END $$; \
         CREATE TRIGGER reject_retained_root BEFORE INSERT ON inventory.retained_sweep_roots \
         FOR EACH ROW EXECUTE FUNCTION inventory.reject_retained_root()",
    )
    .execute(&store.pool)
    .await?;
    let account = AccountId::parse("123456789012")?;
    let first = SweepId::new("history-rollback".to_owned())?;
    let plan = full_plan(&account, *store.registry().digest())?;
    assert!(store
        .create_sweep_manifest_with_plan(&first, &account, &plan)
        .await
        .is_err());
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM inventory.sweeps WHERE sweep_id=$1), \
         (SELECT count(*) FROM inventory.sweep_plans WHERE sweep_id=$1), \
         (SELECT count(*) FROM inventory.retained_sweeps WHERE sweep_id=$1), \
         (SELECT count(*) FROM inventory.retained_sweep_lineages WHERE account=$2)",
    )
    .bind(first.as_str())
    .bind(account.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(counts, (0, 0, 0, 0));
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn complete_and_selected_sweeps_have_distinct_terminal_authority() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let digest = *store.registry().digest();
    let full = full_plan(&account, digest)?;
    let selected = selected_plan(&account, digest)?;
    let full_sweep = SweepId::new("history-full-complete".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&full_sweep, &account, &full)
        .await?;
    let root = full.encoded_scopes().first().ok_or("missing planned root")?;
    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &full_sweep, root, Some("complete")).await?;
    record_terminal(&mut tx, &full_sweep, 2).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &full_sweep).await?, "authoritative");

    let selected_sweep = SweepId::new("history-selected-complete".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&selected_sweep, &account, &selected)
        .await?;
    let selected_root = selected.encoded_scopes().first().ok_or("missing selected root")?;
    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &selected_sweep, selected_root, Some("complete")).await?;
    record_terminal(&mut tx, &selected_sweep, 3).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &selected_sweep).await?, "selected");

    let empty_selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &["ec2".to_owned()],
    )?;
    let empty_plan = SweepPlan::new(empty_selection, digest, std::iter::empty())?;
    let empty_sweep = SweepId::new("history-selected-empty".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&empty_sweep, &account, &empty_plan)
        .await?;
    assert_eq!(terminal_status(&store, &empty_sweep).await?, "selected");
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn missing_or_substituted_root_outcomes_never_become_authoritative() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let plan = full_plan(&account, *store.registry().digest())?;
    let missing = SweepId::new("history-missing-outcome".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&missing, &account, &plan)
        .await?;
    let root = plan.encoded_scopes().first().ok_or("missing planned root")?;
    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &missing, root, None).await?;
    record_terminal(&mut tx, &missing, 4).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &missing).await?, "failed");

    let substituted = SweepId::new("history-substituted-root".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&substituted, &account, &plan)
        .await?;
    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &substituted, root, Some("complete")).await?;
    let alternate = ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVolumes")?,
        None,
    )?;
    let alternate = crate::inventory::encode_scope_key(&alternate)?;
    sqlx::query(
        "UPDATE inventory.retained_sweep_roots SET root_scope_key=$2 WHERE sweep_id=$1",
    )
    .bind(substituted.as_str())
    .bind(alternate)
    .execute(&mut *tx)
    .await?;
    record_terminal(&mut tx, &substituted, 5).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &substituted).await?, "failed");
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn failed_sweep_is_an_ordered_hole_and_later_success_does_not_rewrite_it() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let plan = full_plan(&account, *store.registry().digest())?;
    let failed = SweepId::new("history-failed".to_owned())?;
    let recovered = SweepId::new("history-recovered".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&failed, &account, &plan)
        .await?;
    store
        .create_sweep_manifest_with_plan(&recovered, &account, &plan)
        .await?;
    let root = plan.encoded_scopes().first().ok_or("missing planned root")?;
    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &failed, root, Some("failed")).await?;
    record_terminal(&mut tx, &failed, 6).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &failed).await?, "failed");

    let mut tx = store.pool.begin().await?;
    add_terminal_root(&mut tx, &recovered, root, Some("complete")).await?;
    record_terminal(&mut tx, &recovered, 7).await?;
    tx.commit().await?;
    assert_eq!(terminal_status(&store, &recovered).await?, "authoritative");
    assert_eq!(sequence(&store, &failed).await?, 1);
    assert_eq!(sequence(&store, &recovered).await?, 2);
    store.close().await;
    database.finish().await?;
    Ok(())
}
