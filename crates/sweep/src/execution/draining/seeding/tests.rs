use super::ec2_catalog;
use super::*;
use crate::execution::test_transport::{Resources, TestResult};
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{PgStore, SchemaRegistry};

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
) -> TestResult<Vec<(ScopeKey, bool)>> {
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("planned-roots".to_owned())?;
    let index = page::consumer_index::ConsumerIndex::build(catalog)?;
    let cooling = std::collections::HashSet::new();
    let mut plan = plan_enumerations(
        RootPlanningInput {
            catalog,
            scope: RootScopeInput {
                account: &account,
                home: &home,
                sweep: &sweep,
                regions,
            },
            consumers: &index,
            standalone: page_slots.is_none_or(|slots| slots.standalone),
            cooling: &cooling,
        },
        |_, _, _| Ok(()),
    )?;
    let hinted = plan
        .priorities
        .iter()
        .map(|candidate| {
            plan.work
                .get(candidate.root_index)
                .map(|root| root.scope().clone())
        })
        .collect::<Option<std::collections::HashSet<_>>>()
        .ok_or("priority index outside planned roots")?;
    prioritize_roots(&mut plan.work, plan.priorities, page_slots.is_none())?;
    Ok(plan
        .work
        .into_iter()
        .map(|root| {
            let is_hint = hinted.contains(root.scope());
            (root.scope().clone(), is_hint)
        })
        .collect())
}

#[test]
fn standalone_modes_promote_only_the_complete_cold_root_set() -> TestResult {
    let bytes = ec2_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [Region::parse("us-east-1")?];
    let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    let fleet = shared::PageSlots::new(4);
    let expected_claims = ["DescribeAccountAttributes", "DescribeReservedInstances"];
    let expected_fleet_claims = [
        "DescribeAccountAttributes",
        "DescribeCoipPools",
        "DescribeReservedInstances",
        "DescribeSecurityGroupRules",
        "DescribeVpcs",
    ];
    for (slots, standalone) in [(None, true), (Some(&bounded), true), (Some(&fleet), false)] {
        let work = plan_roots(&catalog, &regions, slots)?;
        let observed: Vec<_> = work
            .iter()
            .map(|(scope, hint)| (scope.operation().as_str(), *hint))
            .collect();
        assert_eq!(
            observed,
            [
                ("DescribeAccountAttributes", false),
                ("DescribeCoipPools", standalone),
                ("DescribeReservedInstances", false),
                ("DescribeSecurityGroupRules", standalone),
                ("DescribeVpcs", standalone),
            ],
        );
        let unhinted: Vec<_> = work
            .iter()
            .filter(|(_, hint)| !hint)
            .map(|(scope, _)| scope.operation().as_str())
            .collect();
        let expected_unhinted = if standalone {
            expected_claims.as_slice()
        } else {
            expected_fleet_claims.as_slice()
        };
        assert_eq!(unhinted, expected_unhinted);
    }
    Ok(())
}

#[test]
fn standalone_ec2_roots_keep_non_hinted_claim_order() -> TestResult {
    let bytes = ec2_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [Region::parse("us-east-1")?];
    let expected = ["DescribeAccountAttributes", "DescribeReservedInstances"];
    let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    for slots in [None, Some(&bounded)] {
        let work = plan_roots(&catalog, &regions, slots)?;
        let observed: Vec<_> = work
            .iter()
            .filter(|(_, hint)| !hint)
            .map(|(scope, _)| scope.operation().as_str())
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
        "ListDomains",
        "ListEndpoints",
        "ListModels",
        "ListNotebookInstances",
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
            .map(|(scope, hint)| (scope.operation().as_str(), *hint))
            .collect();
        assert_eq!(observed, expected.map(|operation| (operation, standalone)),);
        assert_eq!(
            work.iter().filter(|(_, hint)| *hint).count(),
            expected_hints,
        );
        let unhinted: Vec<_> = work
            .iter()
            .filter(|(_, hint)| !hint)
            .map(|(scope, _)| scope.operation().as_str())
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
    for scenario in [
        HistoryScenario::Fleet,
        HistoryScenario::Bounded,
        HistoryScenario::Standalone,
    ] {
        run_history_fixture(catalog, &resources, &progress, scenario).await?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum HistoryScenario {
    Fleet,
    Bounded,
    Standalone,
}

async fn run_history_fixture(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    progress: &crate::control::Progress,
    scenario: HistoryScenario,
) -> TestResult {
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let pool = crate::test_store::reader(&database).await?;
    let result =
        exercise_history_scenario(catalog, resources, &store, progress, &pool, scenario).await;
    pool.close().await;
    store.close().await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

async fn seed_prior_outcomes(
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    sweep: &SweepId,
    account: &AccountId,
    region: Region,
) -> TestResult<(ScopeKey, ScopeKey, ScopeKey)> {
    let completed_plan = catalog
        .lookup("ec2", "DescribeSecurityGroupRules")
        .ok_or("missing completed history root")?;
    let completed_scope = scope_key(completed_plan, account, region.clone())?;
    let failed_plan = catalog
        .lookup("ec2", "DescribeCoipPools")
        .ok_or("missing failed history root")?;
    let failed_scope = scope_key(failed_plan, account, region.clone())?;
    let failed_unhinted_plan = catalog
        .lookup("ec2", "DescribeAccountAttributes")
        .ok_or("missing failed unhinted history root")?;
    let failed_unhinted_scope = scope_key(failed_unhinted_plan, account, region)?;
    store.create_sweep_manifest(sweep, account.as_str()).await?;
    seed_history(
        store,
        sweep,
        completed_scope.clone(),
        failed_scope.clone(),
        failed_unhinted_scope.clone(),
    )
    .await?;
    Ok((completed_scope, failed_scope, failed_unhinted_scope))
}
async fn exercise_history_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &PgStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    scenario: HistoryScenario,
) -> TestResult {
    let region = Region::parse("us-east-1")?;
    let regions = [region.clone()];
    let account = AccountId::parse("123456789012")?;
    let history = match scenario {
        HistoryScenario::Fleet => SweepId::new("order-history-fleet".to_owned())?,
        HistoryScenario::Bounded => SweepId::new("order-history-bounded".to_owned())?,
        HistoryScenario::Standalone => SweepId::new("order-history-standalone".to_owned())?,
    };
    let (completed, failed, failed_unhinted) =
        seed_prior_outcomes(catalog, store, &history, &account, region).await?;
    match scenario {
        HistoryScenario::Fleet => {
            seed_fleet_scenario(
                catalog,
                resources,
                store,
                progress,
                pool,
                &account,
                &regions,
                &completed,
                &failed,
                &failed_unhinted,
            )
            .await
        }
        HistoryScenario::Bounded => {
            seed_bounded_scenario(
                catalog,
                resources,
                store,
                progress,
                pool,
                &account,
                &regions,
                &completed,
                &failed,
                &failed_unhinted,
            )
            .await
        }
        HistoryScenario::Standalone => {
            seed_manifest_scenario(
                catalog,
                resources,
                store,
                progress,
                pool,
                &account,
                &regions,
                &completed,
                &failed,
                &failed_unhinted,
            )
            .await
        }
    }
}

async fn seed_fleet_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &PgStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    account: &AccountId,
    regions: &[Region],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-fleet".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    seed_fleet_roots(
        catalog,
        resources,
        store,
        progress,
        pool,
        &sweep,
        account,
        regions,
        completed_scope,
        failed_scope,
        failed_unhinted_scope,
    )
    .await
}

async fn seed_bounded_scenario(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &PgStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    account: &AccountId,
    regions: &[Region],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-bounded".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    let slots = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
    let mut context = resources.runtime(catalog, store, progress)?;
    context.account = account.clone();
    context.page_slots = Some(&slots);
    let counts = seed_enumerations(&context, &sweep, regions, async |_| Ok(()), drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (5, 0));
    assert!(counts.retired.is_empty());
    verify_bounded_seed(
        pool,
        store,
        &sweep,
        catalog,
        regions,
        &slots,
        completed_scope,
        failed_scope,
        failed_unhinted_scope,
    )
    .await?;
    resume_bounded_seed(pool, store, &sweep, account).await
}

async fn verify_bounded_seed(
    pool: &sqlx::PgPool,
    store: &PgStore,
    sweep: &SweepId,
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    slots: &shared::PageSlots,
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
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
        expected_seed_rows(
            catalog,
            regions,
            Some(slots),
            completed_scope,
            failed_scope,
            failed_unhinted_scope,
        )?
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
    store: &PgStore,
    sweep: &SweepId,
    account: &AccountId,
) -> TestResult {
    let expired = sqlx::query("UPDATE work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1")
        .bind(sweep.as_str())
        .execute(pool)
        .await?;
    assert_eq!(usize::try_from(expired.rows_affected())?, 5);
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
    store: &PgStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    account: &AccountId,
    regions: &[Region],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let sweep = SweepId::new("order-resume".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    let mut context = resources.runtime(catalog, store, progress)?;
    context.account = account.clone();
    context.page_slots = None;
    let counts = seed_enumerations(&context, &sweep, regions, async |_| Ok(()), drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (5, 0));
    assert!(counts.retired.is_empty());
    verify_seeded_claim_order(
        pool,
        store,
        &sweep,
        account,
        catalog,
        regions,
        completed_scope,
        failed_scope,
        failed_unhinted_scope,
    )
    .await
}

async fn seed_fleet_roots(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    store: &PgStore,
    progress: &crate::control::Progress,
    pool: &sqlx::PgPool,
    sweep: &SweepId,
    account: &AccountId,
    regions: &[Region],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let slots = shared::PageSlots::new(4);
    let mut context = resources.runtime(catalog, store, progress)?;
    context.account = account.clone();
    context.page_slots = Some(&slots);
    let counts = seed_enumerations(&context, sweep, regions, async |_| Ok(()), drop).await?;
    assert_eq!((counts.scheduled, counts.unavailable), (5, 0));
    assert!(counts.retired.is_empty());
    let rows = work_rows(pool, sweep).await?;
    assert_eq!(
        rows,
        expected_seed_rows(
            catalog,
            regions,
            Some(&slots),
            completed_scope,
            failed_scope,
            failed_unhinted_scope,
        )?,
    );
    assert_eq!(
        rows.iter()
            .filter(|(_, _, early_start)| *early_start)
            .count(),
        0,
    );
    let expected = queue_claim_order(pool, sweep).await?;
    let expected_unhinted = unhinted_claim_order(pool, sweep).await?;
    assert!(expected_unhinted.len() >= 2);
    let first_claims = claim_and_complete_all(store, sweep, expected.len()).await?;
    assert_eq!(first_claims, expected);
    assert_eq!(first_claims, expected_unhinted);
    Ok(())
}

fn expected_seed_rows(
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    slots: Option<&shared::PageSlots>,
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult<Vec<(ScopeKey, i64, bool)>> {
    let mut rows: Vec<_> = plan_roots(catalog, regions, slots)?
        .into_iter()
        .map(|(scope, hint)| {
            let last_complete = if &scope == completed_scope { 1_000 } else { -1 };
            if &scope == failed_scope || &scope == failed_unhinted_scope {
                assert_eq!(last_complete, -1);
            }
            if &scope == failed_unhinted_scope {
                assert!(!hint);
            }
            let early_start = hint && &scope != completed_scope;
            (scope, last_complete, early_start)
        })
        .collect();
    rows.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    Ok(rows)
}

async fn work_rows(pool: &sqlx::PgPool, sweep: &SweepId) -> TestResult<Vec<(ScopeKey, i64, bool)>> {
    let rows: Vec<(Vec<u8>, i64, bool)> = sqlx::query_as(
        "SELECT scope_key,last_complete,early_start FROM work_queue WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    let mut inner_rows = rows
        .into_iter()
        .map(|(scope, last_complete, early_start)| {
            Ok((
                inventory_engine::inventory::decode_scope_key(&scope)?,
                last_complete,
                early_start,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    inner_rows.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    Ok(inner_rows)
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

async fn seed_history(
    store: &PgStore,
    sweep: &SweepId,
    completed_scope: ScopeKey,
    failed_scope: ScopeKey,
    failed_unhinted_scope: ScopeKey,
) -> TestResult {
    let works = [
        WorkSpec::new(sweep.clone(), completed_scope.clone(), None, Vec::new())?,
        WorkSpec::new(sweep.clone(), failed_scope.clone(), None, Vec::new())?,
        WorkSpec::new(
            sweep.clone(),
            failed_unhinted_scope.clone(),
            None,
            Vec::new(),
        )?,
    ];
    store.seed_works(&works).await?;
    for _ in 0..works.len() {
        let lease = store
            .claim(sweep, 1, 60_000)
            .await?
            .ok_or("missing history claim")?;
        finish_history_lease(
            store,
            lease,
            &completed_scope,
            &failed_scope,
            &failed_unhinted_scope,
        )
        .await?;
    }
    Ok(())
}

async fn finish_history_lease(
    store: &PgStore,
    lease: inventory_engine::inventory::WorkLease,
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let outcome = if lease.scope() == completed_scope {
        ScopeOutcome::Complete
    } else if lease.scope() == failed_scope || lease.scope() == failed_unhinted_scope {
        ScopeOutcome::Failed
    } else {
        return Err("claimed an unexpected history scope".into());
    };
    store.finish_scope(lease, outcome, 1_000, None).await?;
    Ok(())
}

async fn verify_seeded_claim_order(
    pool: &sqlx::PgPool,
    store: &PgStore,
    sweep: &SweepId,
    account: &AccountId,
    catalog: &RuntimeCatalog<'_>,
    regions: &[Region],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let rows: Vec<(Vec<u8>, i64, bool)> = sqlx::query_as(
        "SELECT scope_key,last_complete,early_start FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(rows.len(), 5);
    let mut actual = rows
        .iter()
        .map(|(bytes, last_complete, early_start)| {
            Ok((
                inventory_engine::inventory::decode_scope_key(bytes)?,
                *last_complete,
                *early_start,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    actual.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        actual,
        expected_seed_rows(
            catalog,
            regions,
            None,
            completed_scope,
            failed_scope,
            failed_unhinted_scope,
        )?,
    );
    verify_seeded_roots(&rows, completed_scope, failed_scope, failed_unhinted_scope)?;
    verify_initial_claim_order(pool, store, sweep, &rows).await?;
    let expected = queue_claim_order(pool, sweep).await?;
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

async fn verify_initial_claim_order(
    pool: &sqlx::PgPool,
    store: &PgStore,
    sweep: &SweepId,
    rows: &[(Vec<u8>, i64, bool)],
) -> TestResult {
    let expected = queue_claim_order(pool, sweep).await?;
    let expected_unhinted = unhinted_claim_order(pool, sweep).await?;
    let non_hinted: Vec<_> = rows
        .iter()
        .filter(|(_, _, early_start)| !early_start)
        .map(|(scope_bytes, _, _)| inventory_engine::inventory::decode_scope_key(scope_bytes))
        .collect::<Result<_, _>>()?;
    assert!(non_hinted.len() >= 2);
    assert_eq!(expected_unhinted.len(), non_hinted.len());
    let first_claims = claim_all(store, sweep, expected.len()).await?;
    assert_eq!(first_claims, expected);
    let observed_non_hinted: Vec<_> = first_claims
        .iter()
        .filter(|scope| non_hinted.contains(scope))
        .cloned()
        .collect();
    assert_eq!(observed_non_hinted, expected_unhinted);
    Ok(())
}

fn verify_seeded_roots(
    rows: &[(Vec<u8>, i64, bool)],
    completed_scope: &ScopeKey,
    failed_scope: &ScopeKey,
    failed_unhinted_scope: &ScopeKey,
) -> TestResult {
    let mut operations = Vec::with_capacity(rows.len());
    let mut last_completes = Vec::with_capacity(rows.len());
    let mut found_history = false;
    let mut found_failed_history = false;
    let mut found_failed_unhinted_history = false;
    for (scope_bytes, last_complete, early_start) in rows {
        let scope = inventory_engine::inventory::decode_scope_key(scope_bytes)?;
        last_completes.push((scope.operation().as_str().to_owned(), *last_complete));
        operations.push(scope.operation().as_str().to_owned());
        if &scope == completed_scope {
            assert_eq!(*last_complete, 1_000);
            assert!(!early_start);
            found_history = true;
        }
        if &scope == failed_scope {
            assert_eq!(*last_complete, -1);
            found_failed_history = true;
        }
        if &scope == failed_unhinted_scope {
            assert_eq!(*last_complete, -1);
            assert!(!early_start);
            found_failed_unhinted_history = true;
        }
    }
    assert!(found_history);
    assert!(found_failed_history);
    assert!(found_failed_unhinted_history);
    assert_root_operations(&mut operations);
    last_completes.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        last_completes,
        [
            ("DescribeAccountAttributes".to_owned(), -1),
            ("DescribeCoipPools".to_owned(), -1),
            ("DescribeReservedInstances".to_owned(), -1),
            ("DescribeSecurityGroupRules".to_owned(), 1_000),
            ("DescribeVpcs".to_owned(), -1),
        ],
    );
    Ok(())
}

fn assert_root_operations(operations: &mut Vec<String>) {
    operations.sort();
    assert_eq!(
        operations.as_slice(),
        [
            "DescribeAccountAttributes".to_owned(),
            "DescribeCoipPools".to_owned(),
            "DescribeReservedInstances".to_owned(),
            "DescribeSecurityGroupRules".to_owned(),
            "DescribeVpcs".to_owned(),
        ]
        .as_slice(),
    );
}

async fn claim_and_complete_all(
    store: &PgStore,
    sweep: &SweepId,
    expected: usize,
) -> TestResult<Vec<ScopeKey>> {
    let mut scopes = Vec::with_capacity(expected);
    for _ in 0..expected {
        let lease = store.claim(sweep, 1, 60_000).await?.ok_or("missing root")?;
        scopes.push(lease.scope().clone());
        store
            .finish_scope(lease, ScopeOutcome::Complete, 1, None)
            .await?;
    }
    Ok(scopes)
}

async fn claim_all(store: &PgStore, sweep: &SweepId, expected: usize) -> TestResult<Vec<ScopeKey>> {
    let mut scopes = Vec::with_capacity(expected);
    for _ in 0..expected {
        let lease = store.claim(sweep, 1, 60_000).await?.ok_or("missing root")?;
        scopes.push(lease.scope().clone());
    }
    Ok(scopes)
}
