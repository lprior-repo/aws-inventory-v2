use super::super::{retained_history::record_terminal, success};
use super::*;
use crate::inventory::{
    CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepPartition,
    SweepPlan, SweepSelection, SweepSelectionMode, WorkSpec, postgres::work::seed,
};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_core::record::ContentHash;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Postgres, Transaction};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn work(sweep: &SweepId, index: usize) -> TestResult<WorkSpec> {
    let mut scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("fixture")?,
        OperationId::parse(&format!("Describe{}", index / 4))?,
        None,
    )?;
    match index % 4 {
        0 => {}
        1 => scope = scope.with_branch("branch".to_owned())?,
        value => scope = scope.with_context(ContentHash::from_bytes([u8::try_from(value)?; 32])),
    }
    Ok(WorkSpec::new(sweep.clone(), scope, None, vec![9])?)
}

fn full_plan(account: &AccountId, digest: [u8; 32], root: &ScopeKey) -> TestResult<SweepPlan> {
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    Ok(SweepPlan::new(selection, digest, [root])?)
}

fn selected_plan(account: &AccountId, digest: [u8; 32], root: &ScopeKey) -> TestResult<SweepPlan> {
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &["fixture".to_owned()],
    )?;
    Ok(SweepPlan::new(selection, digest, [root])?)
}

async fn store() -> TestResult<(TestDatabase, PgStore)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let catalog_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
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

async fn complete_roster(tx: &mut Transaction<'_, Postgres>, sweep: &SweepId) -> TestResult {
    sqlx::query("ANALYZE inventory.work_queue")
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "WITH input AS (SELECT scope_key,row_number() OVER (ORDER BY scope_key) AS i \
         FROM inventory.work_queue WHERE sweep_id=$1), \
         updated AS (UPDATE inventory.work_queue w SET state=2,generation=2, \
           authority_generation=2,authority_complete=(i%7<>0)::int,last_complete=1,lease_until=0, \
           authority_key=CASE WHEN i%3=0 THEN NULL ELSE w.authority_key END \
         FROM input WHERE w.sweep_id=$1 AND w.scope_key=input.scope_key \
         RETURNING w.scope_key,i) \
         INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail) \
         SELECT $1,scope_key,'complete',1,NULL FROM updated \
         ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome, \
           observed_at=EXCLUDED.observed_at,detail=EXCLUDED.detail",
    )
    .bind(sweep.as_str())
    .execute(&mut **tx)
    .await?;
    assert!(success::record(tx, sweep, 1).await?);
    record_terminal(tx, sweep, 2).await?;
    Ok(())
}

async fn prepare(
    store: &PgStore,
    account: &AccountId,
    sweep: &SweepId,
    plan: &SweepPlan,
    root: &WorkSpec,
    count: usize,
) -> TestResult {
    store
        .create_sweep_manifest_with_plan(sweep, account, plan)
        .await?;
    let root_key = plan
        .encoded_scopes()
        .first()
        .ok_or("missing planned root")?
        .clone();
    let works = (1..count)
        .map(|index| work(sweep, index))
        .collect::<TestResult<Vec<_>>>()?;
    let mut tx = store.pool.begin().await?;
    seed::insert(&mut tx, sweep, std::slice::from_ref(root), 0, false).await?;
    for batch in works.chunks(5000) {
        seed::insert_admitted(&mut tx, sweep, batch, 0, root_key.clone()).await?;
    }
    complete_roster(&mut tx, sweep).await?;
    tx.commit().await?;
    Ok(())
}

async fn history(store: &PgStore, account: &AccountId) -> TestResult {
    let full_sweep = SweepId::new("mixed-history-full".to_owned())?;
    let full_root = work(&full_sweep, 0)?;
    let full = full_plan(account, *store.registry().digest(), full_root.scope())?;
    prepare(store, account, &full_sweep, &full, &full_root, 1).await?;

    let selected_sweep = SweepId::new("mixed-history-selected".to_owned())?;
    let selected_root = work(&selected_sweep, 0)?;
    let selected = selected_plan(account, *store.registry().digest(), selected_root.scope())?;
    prepare(
        store,
        account,
        &selected_sweep,
        &selected,
        &selected_root,
        1,
    )
    .await?;
    Ok(())
}

async fn expected_authorities(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> TestResult<BTreeMap<Vec<u8>, (bool, bool)>> {
    let mut expected = BTreeMap::new();
    let mut rows = sqlx::query(
        "SELECT w.scope_key,w.bindings,o.outcome,w.authority_complete \
         FROM inventory.work_queue w LEFT JOIN inventory.scope_outcomes o \
           ON o.sweep_id=w.sweep_id AND o.scope_key=w.scope_key \
         WHERE w.sweep_id=$1 AND w.generation>0 AND w.authority_generation=w.generation",
    )
    .bind(sweep.as_str())
    .fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        let scope = persisted_scope(row.try_get("scope_key")?)?;
        let source = ownership_scope_bytes(&scope, row.try_get("bindings")?)?;
        reduce(
            &mut expected,
            source,
            row.try_get::<Option<&str>, _>("outcome")? == Some("complete"),
            row.try_get::<i64, _>("authority_complete")? != 0,
        );
    }
    drop(rows);
    Ok(expected)
}

async fn assert_actual(
    tx: &mut Transaction<'_, Postgres>,
    mut expected: BTreeMap<Vec<u8>, (bool, bool)>,
) -> TestResult {
    let mut actual =
        sqlx::query("SELECT source,complete,prefix FROM inventory_complete_authorities")
            .fetch(&mut **tx);
    while let Some(row) = actual.try_next().await? {
        assert_eq!(
            expected.remove(row.try_get::<&[u8], _>("source")?),
            Some((row.try_get("complete")?, row.try_get("prefix")?))
        );
    }
    drop(actual);
    assert!(expected.is_empty());
    Ok(())
}

async fn compare(store: &PgStore) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    history(store, &account).await?;
    for count in [1, 999, 1000, 1001, 23_893, 100_000] {
        let sweep = SweepId::new(format!("mixed-{count}"))?;
        let root = work(&sweep, 0)?;
        let plan = full_plan(&account, *store.registry().digest(), root.scope())?;
        prepare(store, &account, &sweep, &plan, &root, count).await?;
        let mut tx = store.pool.begin().await?;
        let expected = expected_authorities(&mut tx, &sweep).await?;
        stage(&mut tx, &sweep).await?;
        assert_actual(&mut tx, expected).await?;
        tx.rollback().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and generated catalog"]
async fn postgres_aggregate_matches_legacy_authority_for_mixed_writers() -> TestResult {
    let (database, store) = store().await?;
    let result = compare(&store).await;
    store.close().await;
    database.finish().await?;
    result
}
