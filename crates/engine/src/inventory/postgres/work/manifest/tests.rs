use super::*;
use crate::inventory::{
    CompleteCatalog, DatabaseUrl, PageCommit, PgWriteConfig, SchemaRegistry, SweepPartition,
    SweepSelection, SweepSelectionMode, WorkSpec,
};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_harness::postgres::{TestDatabase, admin_url};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn registry() -> TestResult<SchemaRegistry> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    let bytes = std::fs::read(path)?;
    let catalog = CompleteCatalog::from_bytes(&bytes)?;
    Ok(SchemaRegistry::from_complete(&catalog)?)
}

fn full_plan(account: &AccountId, catalog_digest: [u8; 32]) -> TestResult<SweepPlan> {
    let scope = ScopeKey::new(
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
    Ok(SweepPlan::new(selection, catalog_digest, [&scope])?)
}

fn empty_selected_plan(account: &AccountId, catalog_digest: [u8; 32]) -> TestResult<SweepPlan> {
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &["ec2".to_owned()],
    )?;
    Ok(SweepPlan::new(
        selection,
        catalog_digest,
        std::iter::empty(),
    )?)
}

fn selected_plan(
    account: &AccountId,
    catalog_digest: [u8; 32],
) -> TestResult<(SweepPlan, ScopeKey)> {
    let scope = ScopeKey::new(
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
    Ok((SweepPlan::new(selection, catalog_digest, [&scope])?, scope))
}

async fn assert_mismatched_replays_rejected(
    store: &PgStore,
    sweep: &SweepId,
    account: &AccountId,
    catalog_digest: [u8; 32],
    original: &SweepPlan,
) -> TestResult {
    let changed = empty_selected_plan(account, catalog_digest)?;
    assert!(
        store
            .create_sweep_manifest_with_plan(sweep, account, &changed)
            .await
            .is_err()
    );
    let scope = ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVolumes")?,
        None,
    )?;
    let replacement = SweepPlan::new(original.selection().clone(), catalog_digest, [&scope])?;
    assert!(
        store
            .create_sweep_manifest_with_plan(sweep, account, &replacement)
            .await
            .is_err()
    );
    Ok(())
}

async fn assert_catalog_mismatch_rejected(store: &PgStore, account: &AccountId) -> TestResult {
    let sweep = SweepId::new("plan-catalog-mismatch".to_owned())?;
    let plan = full_plan(account, [9; 32])?;
    assert!(
        store
            .create_sweep_manifest_with_plan(&sweep, account, &plan)
            .await
            .is_err()
    );
    let manifests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.sweeps WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(&store.pool)
            .await?;
    assert_eq!(manifests, 0);
    Ok(())
}

async fn assert_stored_scopes(store: &PgStore, sweep: &SweepId, plan: &SweepPlan) -> TestResult {
    let scopes: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(&store.pool)
    .await?;
    assert_eq!(scopes, plan.encoded_scopes());
    Ok(())
}

async fn store() -> TestResult<(TestDatabase, PgStore)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let catalog = registry()?;
    let store = PgStore::create_fresh(
        &DatabaseUrl::parse(database.url())?,
        catalog,
        PgWriteConfig::default(),
    )
    .await?;
    Ok((database, store))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn plan_rows_are_atomic_canonical_and_replay_checked() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("plan-full".to_owned())?;
    let catalog_digest = *store.registry.digest();
    assert_catalog_mismatch_rejected(&store, &account).await?;
    let plan = full_plan(&account, catalog_digest)?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    let retained: (i64, String, bool) = sqlx::query_as(
        "SELECT sequence,status,terminalized FROM inventory.retained_sweeps WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(retained.0, 1);
    assert_eq!(retained.1, "open");
    assert!(!retained.2);
    let rows: (String, i64, i64, Vec<u8>, Vec<u8>) = sqlx::query_as(
        "SELECT p.selection_mode,p.planned_count, \
         (SELECT count(*) FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=p.sweep_id), \
         p.catalog_digest,p.authority_fingerprint FROM inventory.sweep_plans p WHERE p.sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(rows.0, "full");
    assert_eq!(rows.1, 1);
    assert_eq!(rows.2, 1);
    assert_eq!(rows.3.as_slice(), catalog_digest);
    assert_eq!(rows.4.as_slice(), plan.authority_fingerprint());

    assert_mismatched_replays_rejected(&store, &sweep, &account, catalog_digest, &plan).await?;
    assert_stored_scopes(&store, &sweep, &plan).await?;

    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn failed_plan_scope_insert_rolls_back_manifest_and_header() -> TestResult {
    let (database, store) = store().await?;
    sqlx::raw_sql(
        "CREATE FUNCTION inventory.reject_sweep_plan_scope() RETURNS trigger \
         LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'scope insertion rejected'; END $$; \
         CREATE TRIGGER reject_sweep_plan_scope BEFORE INSERT ON inventory.sweep_plan_scopes \
         FOR EACH ROW EXECUTE FUNCTION inventory.reject_sweep_plan_scope()",
    )
    .execute(&store.pool)
    .await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("plan-atomic-failure".to_owned())?;
    let plan = full_plan(&account, *store.registry.digest())?;
    assert!(
        store
            .create_sweep_manifest_with_plan(&sweep, &account, &plan)
            .await
            .is_err()
    );
    let rows: (i64, i64, i64) = sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM inventory.sweeps WHERE sweep_id=$1), \
         (SELECT count(*) FROM inventory.sweep_plans WHERE sweep_id=$1), \
         (SELECT count(*) FROM inventory.sweep_plan_scopes WHERE sweep_id=$1)",
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(rows, (0, 0, 0));
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn child_admission_persists_validated_root_lineage() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("plan-child-lineage".to_owned())?;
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
    let plan = SweepPlan::new(selection, *store.registry.digest(), [&root])?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            root.clone(),
            None,
            Vec::new(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, 1, 10_000)
        .await?
        .ok_or("missing root lease")?;
    let child_scope = ScopeKey::new(
        account,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVolumes")?,
        None,
    )?;
    let child = WorkSpec::new(sweep.clone(), child_scope.clone(), None, Vec::new())?;
    store
        .commit_page(PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: vec![child],
            done: true,
            observed_at_ms: 2,
        })
        .await?;
    let root_key = crate::inventory::encode_scope_key(&root)?;
    let child_key = crate::inventory::encode_scope_key(&child_scope)?;
    let child_lineage: (Option<Vec<u8>>, Option<Vec<u8>>) = sqlx::query_as(
        "SELECT planned_root_scope_key,admitted_by_scope FROM inventory.work_queue \
         WHERE sweep_id=$1 AND scope_key=$2",
    )
    .bind(sweep.as_str())
    .bind(&child_key)
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(child_lineage.0.as_deref(), Some(root_key.as_slice()));
    assert_eq!(child_lineage.1.as_deref(), Some(root_key.as_slice()));
    let mut tx = store.pool.begin().await?;
    let lineage =
        crate::inventory::postgres::work::load_work_scope_lineage(&mut tx, &sweep, &child_key)
            .await?;
    assert_eq!(lineage, Some((plan.authority_fingerprint(), root_key)));
    tx.rollback().await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn admitted_child_keeps_full_plan_root_identity() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("plan-child-lineage".to_owned())?;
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
    let plan = SweepPlan::new(selection, *store.registry.digest(), [&root])?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            root.clone(),
            None,
            Vec::new(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, 1, 10_000)
        .await?
        .ok_or("missing root lease")?;
    let child = ScopeKey::new(
        account,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVolumes")?,
        None,
    )?;
    let page = PageCommit {
        lease,
        observations: Vec::new(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: vec![WorkSpec::new(
            sweep.clone(),
            child.clone(),
            None,
            Vec::new(),
        )?],
        done: true,
        observed_at_ms: 2,
    };
    store.commit_page(page).await?;
    let root_key = crate::inventory::encode_scope_key(&root)?;
    let child_key = crate::inventory::encode_scope_key(&child)?;
    let lineage: (Option<Vec<u8>>, Option<Vec<u8>>) = sqlx::query_as(
        "SELECT planned_root_scope_key,admitted_by_scope FROM inventory.work_queue \
         WHERE sweep_id=$1 AND scope_key=$2",
    )
    .bind(sweep.as_str())
    .bind(&child_key)
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(lineage.0.as_deref(), Some(root_key.as_slice()));
    assert_eq!(lineage.1.as_deref(), Some(root_key.as_slice()));
    let mut tx = store.pool.begin().await?;
    let loaded = load_work_scope_lineage(&mut tx, &sweep, &child_key).await?;
    assert_eq!(loaded, Some((plan.authority_fingerprint(), root_key)));
    tx.rollback().await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn explicit_empty_selected_plan_is_distinct_from_legacy_manifest() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let selected = SweepId::new("plan-selected-empty".to_owned())?;
    let selected_nonempty = SweepId::new("plan-selected-nonempty".to_owned())?;
    let legacy = SweepId::new("plan-legacy".to_owned())?;
    let preexisting = SweepId::new("pre-retained-legacy".to_owned())?;
    let catalog_digest = *store.registry.digest();
    sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES($1,$2,0)")
        .bind(preexisting.as_str())
        .bind(account.as_str())
        .execute(&store.pool)
        .await?;
    assert!(
        store
            .create_sweep_manifest(&preexisting, account.as_str())
            .await
            .is_err()
    );
    let preexisting_retained: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.retained_sweeps WHERE sweep_id=$1")
            .bind(preexisting.as_str())
            .fetch_one(&store.pool)
            .await?;
    assert_eq!(preexisting_retained, 0);
    assert!(
        store
            .create_sweep_manifest(&preexisting, account.as_str())
            .await
            .is_err()
    );
    let (nonempty_plan, nonempty_scope) = selected_plan(&account, catalog_digest)?;
    store
        .create_sweep_manifest_with_plan(&selected_nonempty, &account, &nonempty_plan)
        .await?;
    let trusted: bool = sqlx::query_scalar(
        "SELECT history_trusted FROM inventory.retained_sweep_lineages WHERE account=$1 AND partition='aws'",
    )
    .bind(account.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert!(!trusted);
    let stored_nonempty: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(selected_nonempty.as_str())
    .fetch_all(&store.pool)
    .await?;
    assert_eq!(
        stored_nonempty,
        vec![crate::inventory::encode_scope_key(&nonempty_scope)?]
    );
    store
        .create_sweep_manifest_with_plan(&selected_nonempty, &account, &nonempty_plan)
        .await?;
    let plan = empty_selected_plan(&account, catalog_digest)?;
    store
        .create_sweep_manifest_with_plan(&selected, &account, &plan)
        .await?;
    store
        .create_sweep_manifest_with_plan(&selected, &account, &plan)
        .await?;
    let empty_retained: (i64, String, bool, Option<i64>) = sqlx::query_as(
        "SELECT sequence,status,terminalized,terminal_at FROM inventory.retained_sweeps WHERE sweep_id=$1",
    )
    .bind(selected.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(empty_retained.0, 2);
    assert_eq!(empty_retained.1, "selected");
    assert!(empty_retained.2);
    assert!(empty_retained.3.is_some());
    store
        .create_sweep_manifest(&legacy, account.as_str())
        .await?;
    store
        .create_sweep_manifest(&legacy, account.as_str())
        .await?;
    let legacy_sequence: i64 =
        sqlx::query_scalar("SELECT sequence FROM inventory.retained_sweeps WHERE sweep_id=$1")
            .bind(legacy.as_str())
            .fetch_one(&store.pool)
            .await?;
    assert_eq!(legacy_sequence, 3);
    let sequence_after_gap_replay: i64 = sqlx::query_scalar(
        "SELECT last_sequence FROM inventory.retained_sweep_lineages WHERE account=$1 AND partition='aws'",
    )
    .bind(account.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(sequence_after_gap_replay, 3);
    assert!(
        store
            .create_sweep_manifest_with_plan(&legacy, &account, &plan)
            .await
            .is_err()
    );

    let selected_row: Option<(String, bool, i64, i64)> = sqlx::query_as(
        "SELECT p.selection_mode,p.plan_complete,p.planned_count, \
         (SELECT count(*) FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=p.sweep_id) \
         FROM inventory.sweep_plans p WHERE p.sweep_id=$1",
    )
    .bind(selected.as_str())
    .fetch_optional(&store.pool)
    .await?;
    assert_eq!(selected_row, Some(("selected".to_owned(), true, 0, 0)));
    let completed: (i64, Option<i64>) =
        sqlx::query_as("SELECT completed,ended_at FROM inventory.sweeps WHERE sweep_id=$1")
            .bind(selected.as_str())
            .fetch_one(&store.pool)
            .await?;
    assert_eq!(completed.0, 1);
    assert!(completed.1.is_some_and(|ended_at| ended_at >= 0));
    let legacy_plan: Option<bool> =
        sqlx::query_scalar("SELECT plan_complete FROM inventory.sweep_plans WHERE sweep_id=$1")
            .bind(legacy.as_str())
            .fetch_optional(&store.pool)
            .await?;
    assert_eq!(legacy_plan, None);
    let legacy_metadata: (i64, bool) = sqlx::query_as(
        "SELECT completed, (SELECT count(*) FROM inventory.sweep_plans p WHERE p.sweep_id=s.sweep_id) > 0 \
         FROM inventory.sweeps s WHERE sweep_id=$1",
    )
    .bind(legacy.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(legacy_metadata, (0, false));
    let other = AccountId::parse("123456789013")?;
    assert!(
        store
            .create_sweep_manifest(&legacy, other.as_str())
            .await
            .is_err()
    );
    let replayed_sequence: i64 =
        sqlx::query_scalar("SELECT sequence FROM inventory.retained_sweeps WHERE sweep_id=$1")
            .bind(legacy.as_str())
            .fetch_one(&store.pool)
            .await?;
    assert_eq!(replayed_sequence, legacy_sequence);

    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn finding_4_resumed_fleet_validates_region_selection() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("finding-4".to_owned())?;
    
    // Create initial manifest with two regions
    let regions_two = vec!["us-east-1".to_owned(), "us-west-2".to_owned()];
    store
        .create_fleet_sweep_manifest(&sweep, account.as_str(), SweepPartition::Aws, Some(&regions_two))
        .await?;
    
    // Verify both regions were stored
    let stored_regions: Vec<String> = sqlx::query_scalar(
        "SELECT unnest(regions) FROM inventory.sweeps WHERE sweep_id=$1"
    )
    .bind(sweep.as_str())
    .fetch_all(&store.pool)
    .await?;
    assert_eq!(stored_regions.len(), 2);
    assert!(stored_regions.contains(&"us-east-1".to_owned()));
    assert!(stored_regions.contains(&"us-west-2".to_owned()));

    let resume = async |regions: Option<&[String]>| {
        store
            .create_fleet_sweep_manifest(&sweep, account.as_str(), SweepPartition::Aws, regions)
            .await
    };
    let reordered = vec!["us-west-2".to_owned(), "us-east-1".to_owned()];
    resume(Some(&reordered)).await?;
    assert!(resume(Some(&regions_two[..1])).await.is_err());
    assert!(resume(None).await.is_err());

    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn finding_6_noncommercial_partition_persisted_in_fleet_manifest() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let china_sweep = SweepId::new("finding-6-china".to_owned())?;
    let govcloud_sweep = SweepId::new("finding-6-govcloud".to_owned())?;
    
    // Create manifests with different partitions
    let regions = vec!["cn-north-1".to_owned()];
    store
        .create_fleet_sweep_manifest(&china_sweep, account.as_str(), SweepPartition::AwsCn, Some(&regions))
        .await?;
    
    let regions_gov = vec!["us-gov-west-1".to_owned()];
    store
        .create_fleet_sweep_manifest(&govcloud_sweep, account.as_str(), SweepPartition::AwsUsGov, Some(&regions_gov))
        .await?;
    
    // Verify China partition in sweeps
    let china_partition: String = sqlx::query_scalar(
        "SELECT partition FROM inventory.sweeps WHERE sweep_id=$1"
    )
    .bind(china_sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(china_partition, "aws-cn");
    
    // Verify GovCloud partition in sweeps
    let govcloud_partition: String = sqlx::query_scalar(
        "SELECT partition FROM inventory.sweeps WHERE sweep_id=$1"
    )
    .bind(govcloud_sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(govcloud_partition, "aws-us-gov");
    
    // Verify partitions are also in retained_sweeps
    let retained_china_partition: String = sqlx::query_scalar(
        "SELECT partition FROM inventory.retained_sweeps WHERE sweep_id=$1"
    )
    .bind(china_sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(retained_china_partition, "aws-cn");
    
    let retained_govcloud_partition: String = sqlx::query_scalar(
        "SELECT partition FROM inventory.retained_sweeps WHERE sweep_id=$1"
    )
    .bind(govcloud_sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(retained_govcloud_partition, "aws-us-gov");

    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn finding_7_discovery_failures_dont_strand_manifests() -> TestResult {
    let (database, store) = store().await?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("finding-7".to_owned())?;
    
    // Try to create manifest with empty regions twice (simulating discovery failure)
    let empty_regions: Vec<String> = vec![];
    
    // First attempt
    store
        .create_fleet_sweep_manifest(&sweep, account.as_str(), SweepPartition::Aws, Some(&empty_regions))
        .await?;
    
    // Check that only one manifest exists
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.sweeps WHERE sweep_id=$1"
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(count, 1);
    
    // Second attempt - should not create another manifest since it already exists
    store
        .create_fleet_sweep_manifest(&sweep, account.as_str(), SweepPartition::Aws, Some(&empty_regions))
        .await?;
    
    let count_after_retry: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.sweeps WHERE sweep_id=$1"
    )
    .bind(sweep.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(count_after_retry, 1, "Should not create duplicate manifests");
    
    // Verify no abandoned active sequence exists
    let active_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.sweeps s WHERE s.account=$1 AND s.completed=0"
    )
    .bind(account.as_str())
    .fetch_one(&store.pool)
    .await?;
    assert_eq!(active_count, 1, "Should have exactly one active sweep, not abandoned sequences");

    store.close().await;
    database.finish().await?;
    Ok(())
}
