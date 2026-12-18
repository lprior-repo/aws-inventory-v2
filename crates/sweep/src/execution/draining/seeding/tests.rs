use super::*;

fn sagemaker_catalog() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile(
        "sagemaker",
        "2017-07-24",
        &[
            "ListEndpoints",
            "ListModels",
            "ListNotebookInstances",
            "ListDomains",
            "ListTrainingJobs",
        ],
        None,
        |_, _| Ok(()),
    )
}

fn plan_roots(
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    page_slots: Option<&shared::PageSlots>,
) -> TestResult<Vec<WorkSpec>> {
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("planned-roots".to_owned())?;
    let index = page::consumer_index::ConsumerIndex::build(catalog)?;
    let cooling = std::collections::HashSet::new();
    let (mut work, priorities) = plan_enumerations(
        catalog,
        &account,
        &home,
        &sweep,
        regions,
        &index,
        page_slots.is_none_or(|slots| slots.standalone),
        &cooling,
        |_, _, _| Ok(()),
    )?;
    prioritize_roots(&mut work, priorities, false)?;
    Ok(work)
}

#[test]
fn standalone_modes_promote_only_the_complete_cold_root_set() -> TestResult {
    let bytes = ec2_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [Region::parse("us-east-1")?];
    let expected = [
        ("DescribeVpcs", true),
        ("GetVpcResourcesBlockingEncryptionEnforcement", false),
        ("DescribeSecurityGroupRules", true),
        ("DescribeCoipPools", true),
        ("DescribeAccountAttributes", false),
        ("DescribeReservedInstances", false),
    ];
    let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    let fleet = shared::PageSlots::new(4);
    for (slots, standalone) in [(None, true), (Some(&bounded), true), (Some(&fleet), false)] {
        let work = plan_roots(&catalog, &regions, slots)?;
        let observed: Vec<_> = work
            .iter()
            .map(|root| (root.scope().operation().as_str(), root.early_start()))
            .collect();
        assert_eq!(
            observed,
            expected.map(|(operation, hint)| (operation, hint && standalone)),
        );
        let unhinted: Vec<_> = work
            .iter()
            .filter(|root| !root.early_start())
            .map(|root| root.scope().operation().as_str())
            .collect();
        assert_eq!(
            unhinted,
            [
                "GetVpcResourcesBlockingEncryptionEnforcement",
                "DescribeAccountAttributes",
                "DescribeReservedInstances",
            ],
        );
    }
    Ok(())
}

#[test]
fn standalone_ec2_roots_keep_non_hinted_claim_order() -> TestResult {
    let bytes = ec2_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [Region::parse("us-east-1")?];
    let expected = [
        "GetVpcResourcesBlockingEncryptionEnforcement",
        "DescribeAccountAttributes",
        "DescribeReservedInstances",
    ];
    let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    for slots in [None, Some(&bounded)] {
        let work = plan_roots(&catalog, &regions, slots)?;
        let observed: Vec<_> = work
            .iter()
            .filter(|root| !root.early_start())
            .map(|root| root.scope().operation().as_str())
            .collect();
        assert_eq!(observed, expected);
    }
    Ok(())
}

#[test]
fn paged_sagemaker_roots_are_cold_standalone_but_not_fleet_hinted() -> TestResult {
    let bytes = sagemaker_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [Region::parse("us-east-1")?];
    let expected = [
        "ListEndpoints",
        "ListModels",
        "ListNotebookInstances",
        "ListDomains",
        "ListTrainingJobs",
    ];
    let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    let fleet = shared::PageSlots::new(4);
    for (slots, standalone, expected_hints) in [
        (None, true, 5_usize),
        (Some(&bounded), true, 5),
        (Some(&fleet), false, 0),
    ] {
        let work = plan_roots(&catalog, &regions, slots)?;
        let observed: Vec<_> = work
            .iter()
            .map(|root| (root.scope().operation().as_str(), root.early_start()))
            .collect();
        assert_eq!(observed, expected.map(|operation| (operation, standalone)),);
        assert_eq!(
            work.iter().filter(|root| root.early_start()).count(),
            expected_hints,
        );
        let unhinted: Vec<_> = work
            .iter()
            .filter(|root| !root.early_start())
            .map(|root| root.scope().operation().as_str())
            .collect();
        if standalone {
            assert!(unhinted.is_empty());
        } else {
            assert_eq!(unhinted, expected);
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn seeded_history_and_resume_keep_actual_claim_priority_and_complete_work() -> TestResult {
    let bytes = ec2_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let database_result = run_seeded_history_scenarios(&catalog).await;
    database_result
}

async fn run_seeded_history_scenarios(catalog: &RuntimeCatalog<'_>) -> TestResult {
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let pool = crate::test_store::reader(&database).await?;
    let result =
        exercise_seeded_history_scenarios(catalog, &resources, &store, &progress, &pool).await;
    pool.close().await;
    store.close().await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

async fn exercise_seeded_history_scenarios(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &impl InventoryStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let regions = [Region::parse("us-east-1")?];
    let history_sweep = SweepId::new("order-history".to_owned())?;
    let historical_plan = catalog
        .lookup("ec2", "DescribeSecurityGroupRules")
        .ok_or("missing historical root")?;
    let historical_scope = scope_key(historical_plan, &account, regions[0].clone())?;
    store
        .create_sweep_manifest(&history_sweep, account.as_str())
        .await?;
    seed_completed_history(store, &history_sweep, historical_scope.clone()).await?;
    seed_fleet_scenario(
        catalog,
        resources,
        store,
        progress,
        pool,
        &regions,
        &historical_scope,
    )
    .await?;
    seed_bounded_scenario(
        catalog,
        resources,
        store,
        progress,
        pool,
        &account,
        &regions,
        &historical_scope,
    )
    .await?;
    seed_manifest_scenario(
        catalog,
        resources,
        store,
        progress,
        pool,
        &account,
        &regions,
        &historical_scope,
    )
    .await
}

async fn seed_fleet_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &impl InventoryStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    regions: &[Region],
    historical_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-fleet".to_owned())?;
    store.create_sweep_manifest(&sweep, "123456789012").await?;
    seed_fleet_roots(
        catalog,
        resources,
        store,
        progress,
        pool,
        &sweep,
        regions,
        historical_scope,
    )
    .await
}

async fn seed_bounded_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &impl InventoryStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    account: &AccountId,
    regions: &[Region],
    historical_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-bounded".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    let slots = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    let mut context = resources.runtime(catalog, store, progress)?;
    context.page_slots = Some(&slots);
    let counts = seed_enumerations(&context, &sweep, regions, drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (6, 0));
    assert!(counts.retired.is_empty());
    verify_bounded_seed(
        pool,
        store,
        &sweep,
        catalog,
        regions,
        &slots,
        historical_scope,
    )
    .await?;
    resume_bounded_seed(pool, store, &sweep, account).await
}

async fn verify_bounded_seed(
    pool: &sqlx::PgPool,
    store: &impl InventoryStore,
    sweep: &SweepId,
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    slots: &shared::PageSlots,
    historical_scope: &ScopeKey,
) -> TestResult {
    let hints: i64 =
        sqlx::query_scalar("SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND early_start")
            .bind(sweep.as_str())
            .fetch_one(pool)
            .await?;
    assert_eq!(hints, 2);
    let expected_order = queue_claim_order(pool, sweep).await?;
    let expected_unhinted = unhinted_claim_order(pool, sweep).await?;
    assert_eq!(
        work_rows(pool, sweep).await?,
        expected_seed_rows(catalog, regions, Some(slots), historical_scope)?
    );
    let claims = claim_all(store, sweep, expected_order.len()).await?;
    assert_eq!(claims, expected_order);
    let unhinted: Vec<_> = claims
        .iter()
        .filter(|scope| expected_unhinted.contains(scope))
        .cloned()
        .collect();
    assert_eq!(unhinted, expected_unhinted);
    Ok(())
}

async fn resume_bounded_seed(
    pool: &sqlx::PgPool,
    store: &impl InventoryStore,
    sweep: &SweepId,
    account: &AccountId,
) -> TestResult {
    let expired = sqlx::query("UPDATE work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1")
        .bind(sweep.as_str())
        .execute(pool)
        .await?;
    assert_eq!(usize::try_from(expired.rows_affected())?, 6);
    store.resume_sweep(sweep, account).await?;
    let expected = queue_claim_order(pool, sweep).await?;
    assert_eq!(
        claim_and_complete_all(store, sweep, expected.len()).await?,
        expected
    );
    Ok(())
}

async fn seed_manifest_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &impl InventoryStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    account: &AccountId,
    regions: &[Region],
    historical_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-resume".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    let mut context = resources.runtime(catalog, store, progress)?;
    context.page_slots = None;
    let counts = seed_enumerations(&context, &sweep, regions, drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (6, 0));
    assert!(counts.retired.is_empty());
    verify_seeded_claim_order(pool, store, &sweep, account, historical_scope).await
}

async fn seed_fleet_roots(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &impl InventoryStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    sweep: &SweepId,
    regions: &[Region],
    historical_scope: &ScopeKey,
) -> TestResult {
    let slots = shared::PageSlots::new(4);
    let mut context = resources.runtime(catalog, store, progress)?;
    context.page_slots = Some(&slots);
    let counts = seed_enumerations(&context, sweep, regions, drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (6, 0));
    assert!(counts.retired.is_empty());
    let rows = work_rows(pool, sweep).await?;
    assert_eq!(
        rows,
        expected_seed_rows(catalog, regions, Some(&slots), historical_scope)?,
    );
    assert_eq!(
        rows.iter()
            .filter(|(_, _, early_start)| *early_start)
            .count(),
        0,
    );
    let expected = queue_claim_order(pool, sweep).await?;
    let first_claims = claim_and_complete_all(store, sweep, expected.len()).await?;
    assert_eq!(first_claims, expected);
    let unhinted = unhinted_claim_order(pool, sweep).await?;
    assert_eq!(first_claims, unhinted);
    assert!(unhinted.len() >= 2);
    Ok(())
}

fn expected_seed_rows(
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    slots: Option<&shared::PageSlots>,
    historical_scope: &ScopeKey,
) -> TestResult<Vec<(Vec<u8>, i64, bool)>> {
    let mut rows = plan_roots(catalog, regions, slots)?
        .into_iter()
        .map(|root| {
            let last_complete = if root.scope() == historical_scope {
                1_000
            } else {
                -1
            };
            Ok((
                inventory_engine::inventory::work::transitions::encode_scope(root.scope())?,
                last_complete,
                root.early_start() && root.scope() != historical_scope,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    rows.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    Ok(rows)
}

async fn work_rows(pool: &sqlx::PgPool, sweep: &SweepId) -> TestResult<Vec<(Vec<u8>, i64, bool)>> {
    Ok(sqlx::query_as(
        "SELECT scope_key,last_complete,early_start FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?)
}

async fn queue_claim_order(pool: &sqlx::PgPool, sweep: &SweepId) -> TestResult<Vec<ScopeKey>> {
    decode_order(
        sqlx::query_scalar(
            "SELECT scope_key FROM work_queue WHERE sweep_id=$1 ORDER BY last_complete,early_start DESC,md5(scope_key)::uuid,scope_key",
        )
        .bind(sweep.as_str())
        .fetch_all(pool)
        .await?,
    )
}

async fn unhinted_claim_order(pool: &sqlx::PgPool, sweep: &SweepId) -> TestResult<Vec<ScopeKey>> {
    decode_order(
        sqlx::query_scalar(
            "SELECT scope_key FROM work_queue WHERE sweep_id=$1 AND NOT early_start ORDER BY last_complete,early_start DESC,md5(scope_key)::uuid,scope_key",
        )
        .bind(sweep.as_str())
        .fetch_all(pool)
        .await?,
    )
}

fn decode_order(encoded: Vec<Vec<u8>>) -> TestResult<Vec<ScopeKey>> {
    encoded
        .into_iter()
        .map(|scope| inventory_engine::inventory::decode_scope_key(&scope))
        .collect::<Result<_, _>>()
        .map_err(Into::into)
}

async fn seed_completed_history(
    store: &impl InventoryStore,
    sweep: &SweepId,
    scope: ScopeKey,
) -> TestResult {
    let work = WorkSpec::new(sweep.clone(), scope, None, Vec::new())?;
    store.seed_works(&[work]).await?;
    let lease = store
        .claim(sweep, 1, 60_000)
        .await?
        .ok_or("missing history claim")?;
    store
        .finish_scope(
            lease,
            inventory_engine::inventory::ScopeOutcome::Complete,
            1_000,
            None,
        )
        .await?;
    Ok(())
}

async fn verify_seeded_claim_order(
    pool: &sqlx::PgPool,
    store: &impl InventoryStore,
    sweep: &SweepId,
    account: &AccountId,
    historical_scope: &ScopeKey,
) -> TestResult {
    let rows: Vec<(Vec<u8>, i64, bool)> = sqlx::query_as(
        "SELECT scope_key,last_complete,early_start FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(rows.len(), 6);
    verify_seeded_roots(&rows, historical_scope)?;
    let expected = queue_claim_order(pool, sweep).await?;
    let expected_unhinted = unhinted_claim_order(pool, sweep).await?;
    let non_hinted: Vec<_> = rows
        .iter()
        .filter(|(_, _, early_start)| !early_start)
        .map(|(scope_bytes, _, _)| inventory_engine::inventory::decode_scope_key(scope_bytes))
        .collect::<Result<_, _>>()?;
    assert!(non_hinted.len() >= 2);
    assert_eq!(expected_unhinted.len(), non_hinted.len());
    let first_claims: Vec<_> = claim_all(store, sweep, expected.len()).await?;
    assert_eq!(first_claims, expected);
    let observed_non_hinted: Vec<_> = first_claims
        .iter()
        .filter(|scope| non_hinted.contains(scope))
        .cloned()
        .collect();
    assert_eq!(observed_non_hinted, expected_unhinted);
    let expired = sqlx::query("UPDATE work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1")
        .bind(sweep.as_str())
        .execute(pool)
        .await?;
    assert_eq!(usize::try_from(expired.rows_affected())?, expected.len());
    store.resume_sweep(sweep, account).await?;
    assert_eq!(
        claim_and_complete_all(store, sweep, expected.len()).await?,
        expected,
    );
    let missing = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND state IN (0,1)",
    )
    .bind(sweep.as_str())
    .fetch_one(pool)
    .await?;
    assert_eq!(missing, 0);
    assert!(store.claim(sweep, 1, 60_000).await?.is_none());
    Ok(())
}

fn verify_seeded_roots(rows: &[(Vec<u8>, i64, bool)], historical_scope: &ScopeKey) -> TestResult {
    let mut operations = Vec::with_capacity(rows.len());
    let mut hints = Vec::new();
    let mut last_completes = Vec::with_capacity(rows.len());
    let mut found_history = false;
    for (scope_bytes, last_complete, early_start) in rows {
        let scope = inventory_engine::inventory::decode_scope_key(scope_bytes)?;
        last_completes.push((scope.operation().as_str().to_owned(), *last_complete));
        operations.push(scope.operation().as_str().to_owned());
        if *early_start {
            hints.push(scope.operation().as_str().to_owned());
        }
        if &scope == historical_scope {
            assert_eq!(*last_complete, 1_000);
            found_history = true;
        }
    }
    assert!(found_history);
    last_completes.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        last_completes,
        [
            ("DescribeAccountAttributes".to_owned(), -1),
            ("DescribeCoipPools".to_owned(), -1),
            ("DescribeReservedInstances".to_owned(), -1),
            ("DescribeSecurityGroupRules".to_owned(), 1_000),
            ("DescribeVpcs".to_owned(), -1),
            (
                "GetVpcResourcesBlockingEncryptionEnforcement".to_owned(),
                -1
            ),
        ],
    );
    operations.sort();
    assert_eq!(
        operations,
        [
            "DescribeAccountAttributes",
            "DescribeCoipPools",
            "DescribeReservedInstances",
            "DescribeSecurityGroupRules",
            "DescribeVpcs",
            "GetVpcResourcesBlockingEncryptionEnforcement",
        ],
    );
    hints.sort();
    assert_eq!(hints, ["DescribeCoipPools", "DescribeVpcs"]);
    Ok(())
}

async fn claim_and_complete_all(
    store: &impl InventoryStore,
    sweep: &SweepId,
    expected: usize,
) -> TestResult<Vec<ScopeKey>> {
    let mut scopes = Vec::with_capacity(expected);
    for _ in 0..expected {
        let lease = store.claim(sweep, 1, 60_000).await?.ok_or("missing root")?;
        scopes.push(lease.scope().clone());
        store
            .finish_scope(
                lease,
                inventory_engine::inventory::ScopeOutcome::Complete,
                1,
                None,
            )
            .await?;
    }
    Ok(scopes)
}

async fn claim_all(
    store: &impl InventoryStore,
    sweep: &SweepId,
    expected: usize,
) -> TestResult<Vec<ScopeKey>> {
    let mut scopes = Vec::with_capacity(expected);
    for _ in 0..expected {
        let lease = store.claim(sweep, 1, 60_000).await?.ok_or("missing root")?;
        scopes.push(lease.scope().clone());
    }
    Ok(scopes)
}
