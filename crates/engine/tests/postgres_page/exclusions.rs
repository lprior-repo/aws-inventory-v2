use super::TestResult;
use super::pages::{claim, create_planned_manifest, key, observation, run, terminal_page, work};
use inventory_core::inventory::{Region, ScopeKey, ScopeOutcome};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{PgStore, StoreError, SweepId, WorkSpec, last_completed_sweep};
use sqlx::PgPool;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn unavailable_child_does_not_block_sweep_completion() -> TestResult {
    run(complete_with_excluded_child).await
}

async fn complete_with_excluded_child(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let sweep = start(store, "excluded-child").await?;
    let lease = claim(store, sweep.as_str(), 100).await?;
    let mut page = terminal_page(lease, Vec::new(), 101);
    let child = work(sweep.as_str(), Some(key("parent")?))?;
    let mut excluded = child.clone();
    excluded.mark_region_unavailable();
    // The second spec conflicts with the first; it cannot introduce work.
    page.children = vec![excluded, child];
    store.commit_page(page).await?;

    assert_eq!(store.sweep_summary(&sweep).await?.work_pending, 0);
    assert_eq!(freshness(pool, &sweep).await?, (1, 101));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn unavailable_child_does_not_prevent_retirement_after_second_authoritative_miss()
-> TestResult {
    run(retire_with_excluded_child).await
}

async fn retire_with_excluded_child(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let observed = start_retirement(store, "observed").await?;
    let lease = claim(store, observed.as_str(), 100).await?;
    let row = observation("retired", [], Exclusions::default())?;
    store
        .commit_page(terminal_page(lease, vec![row], 101))
        .await?;

    let missed = start_retirement(store, "missed-once").await?;
    let lease = claim(store, missed.as_str(), 200).await?;
    store
        .commit_page(terminal_page(lease, Vec::new(), 201))
        .await?;
    assert_eq!(misses(pool).await?, Some(1));

    let sweep = start_retirement(store, "missed-twice").await?;
    let lease = claim(store, sweep.as_str(), 300).await?;
    let mut page = terminal_page(lease, Vec::new(), 301);
    let mut child = work(sweep.as_str(), Some(key("parent")?))?;
    child.mark_region_unavailable();
    page.children.push(child);
    let result = store.commit_page(page).await?;

    assert_eq!(result.stats.resources_deleted, 1);
    assert_eq!(misses(pool).await?, None);
    let resource_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.resources WHERE id='retired'")
            .fetch_one(pool)
            .await?;
    assert_eq!(resource_count, 0);
    assert_eq!(freshness(pool, &sweep).await?, (1, 301));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn only_unavailable_roots_complete_without_claims_or_retirement() -> TestResult {
    run(complete_with_excluded_roots).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn excluded_first_duplicate_roots_complete_without_a_claim() -> TestResult {
    run(async |store, pool, _| {
        let root = work("excluded-first", None)?;
        let sweep = root.sweep().clone();
        let mut excluded = root.clone();
        excluded.mark_region_unavailable();
        store
            .create_sweep_manifest(&sweep, root.scope().account().as_str())
            .await?;
        store.seed_works(&[excluded, root]).await?;

        assert_eq!(store.sweep_summary(&sweep).await?.work_pending, 0);
        assert!(store.claim(&sweep, 100, 20).await?.is_none());
        let (completed, ended_at) = freshness(pool, &sweep).await?;
        assert_eq!(completed, 1);
        assert!(ended_at > 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn exclusions_do_not_complete_a_queue_with_a_runnable_root() -> TestResult {
    run(async |store, pool, _| {
        for (name, duplicate) in [("runnable-first", true), ("distinct-roots", false)] {
            let root = work(name, None)?;
            let sweep = root.sweep().clone();
            let mut excluded = if duplicate {
                root.clone()
            } else {
                let [_, west] = unavailable_roots(name)?;
                west
            };
            excluded.mark_region_unavailable();
            store
                .create_sweep_manifest(&sweep, root.scope().account().as_str())
                .await?;
            store.seed_works(&[root, excluded]).await?;

            assert_eq!(store.sweep_summary(&sweep).await?.work_pending, 1);
            assert_eq!(freshness(pool, &sweep).await?, (0, 0));
            let lease = claim(store, name, 100).await?;
            store
                .commit_page(terminal_page(lease, Vec::new(), 101))
                .await?;
            assert_eq!(freshness(pool, &sweep).await?.0, 1);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completed_exclusions_allow_replay_but_reject_new_roots() -> TestResult {
    run(async |store, pool, _| completed_root_admission(store, pool, "sealed-excluded", true).await)
        .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completed_collection_allows_replay_but_rejects_new_roots() -> TestResult {
    run(async |store, pool, _| {
        completed_root_admission(store, pool, "sealed-collected", false).await
    })
    .await
}

async fn completed_root_admission(
    store: &PgStore,
    pool: &PgPool,
    name: &str,
    excluded: bool,
) -> TestResult {
    let mut initial = work(name, None)?;
    let sweep = initial.sweep().clone();
    let account = initial.scope().account().clone();
    // Use a distinct, registered root; the availability of the initial root
    // must not influence whether that root can reopen a completed sweep ID.
    let [_, west] = unavailable_roots(name)?;
    let distinct = WorkSpec::new(sweep.clone(), west.scope().clone(), None, Vec::new())?;
    assert_ne!(initial.scope(), distinct.scope());
    if excluded {
        initial.mark_region_unavailable();
    }
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    store.seed_works(std::slice::from_ref(&initial)).await?;
    if !excluded {
        let lease = claim(store, name, 100).await?;
        store
            .commit_page(terminal_page(lease, Vec::new(), 101))
            .await?;
    }
    let before = root_admission_rows(pool, &sweep).await?;
    assert_eq!(before.0.0, 1);
    assert!(before.0.1 > 0);
    assert_eq!(store.discover_active_sweep_for(&account).await?, None);

    store.seed_works(std::slice::from_ref(&initial)).await?;
    assert_eq!(root_admission_rows(pool, &sweep).await?, before);

    let rejected = store.seed_works(&[initial.clone(), distinct.clone()]).await;
    // Snapshot before asserting the error, so the unfixed implementation
    // reports the offending mutation as well as the unexpected success.
    let after = root_admission_rows(pool, &sweep).await?;
    assert!(
        matches!(
            &rejected,
            Err(StoreError::Invalid("completed sweep cannot admit new work"))
        ) && before == after,
        "a completed sweep admitted new work: {rejected:?}; before={before:?}; after={after:?}"
    );
    assert_eq!(store.discover_active_sweep_for(&account).await?, None);

    let mut excluded_distinct = distinct.clone();
    excluded_distinct.mark_region_unavailable();
    assert!(matches!(
        store.seed_works(&[excluded_distinct]).await,
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    let mut second_chunk = vec![initial.clone(); 5_000];
    second_chunk.push(distinct.clone());
    assert!(matches!(
        store.seed_works(&second_chunk).await,
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    assert_eq!(root_admission_rows(pool, &sweep).await?, before);
    let fresh = SweepId::new(format!("{name}-fresh"))?;
    let same_root = WorkSpec::new(fresh.clone(), distinct.scope().clone(), None, Vec::new())?;
    store
        .create_sweep_manifest(&fresh, account.as_str())
        .await?;
    store.seed_works(std::slice::from_ref(&same_root)).await?;
    assert_eq!(
        store.discover_active_sweep_for(&account).await?,
        Some(fresh.clone())
    );
    assert!(matches!(
        store.seed_works(std::slice::from_ref(&initial)).await,
        Err(StoreError::ActiveSweepConflict)
    ));
    assert_eq!(root_admission_rows(pool, &sweep).await?, before);
    let lease = claim(store, same_root.sweep().as_str(), 100).await?;
    assert_eq!(lease.scope(), same_root.scope());
    store
        .finish_scope(lease, ScopeOutcome::Partial, 102, Some("partial fixture"))
        .await?;
    assert_eq!(freshness(pool, &fresh).await?, (0, 0));
    let latest = last_completed_sweep(store, account.as_str())
        .await?
        .ok_or("expected original completed sweep")?;
    assert_eq!(
        (latest.sweep_id.as_str(), latest.ended_at_ms),
        (sweep.as_str(), before.0.1)
    );
    Ok(())
}

async fn root_admission_rows(
    pool: &PgPool,
    sweep: &SweepId,
) -> TestResult<((i64, i64), Vec<String>, Vec<String>)> {
    let queue = sqlx::query_scalar(
        "SELECT row_to_json(w)::text FROM inventory.work_queue w WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    let outcomes = sqlx::query_scalar(
        "SELECT row_to_json(o)::text FROM inventory.scope_outcomes o WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    Ok((freshness(pool, sweep).await?, queue, outcomes))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn unmanifested_root_stays_legacy_admissible() -> TestResult {
    run(async |store, pool, _| {
        let initial = work("legacy-first-seed", None)?;
        let sweep = initial.sweep();
        let account = initial.scope().account();
        store.seed_works(std::slice::from_ref(&initial)).await?;
        assert_eq!(store.sweep_manifest_account(sweep).await?, None);
        assert_eq!(
            store.discover_active_sweep_for(account).await?.as_ref(),
            Some(sweep)
        );
        store.seed_works(std::slice::from_ref(&initial)).await?;
        assert_eq!(store.sweep_summary(sweep).await?.work_pending, 1);
        store.create_sweep_manifest(sweep, account.as_str()).await?;
        let lease = claim(store, sweep.as_str(), 100).await?;
        store
            .commit_page(terminal_page(lease, Vec::new(), 101))
            .await?;
        assert_eq!(freshness(pool, sweep).await?, (1, 101));
        Ok(())
    })
    .await
}

async fn complete_with_excluded_roots(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let observed = start(store, "observed").await?;
    let lease = claim(store, observed.as_str(), 100).await?;
    let row = observation("retired", [], Exclusions::default())?;
    store
        .commit_page(terminal_page(lease, vec![row], 101))
        .await?;

    for name in ["unavailable-first", "unavailable-second"] {
        let [first, second] = unavailable_roots(name)?;
        let sweep = first.sweep().clone();
        store
            .create_sweep_manifest(&sweep, first.scope().account().as_str())
            .await?;
        store.seed_works(&[first, second]).await?;

        let summary = store.sweep_summary(&sweep).await?;
        // Region exclusions are durable outcomes, not summary failures.
        assert_eq!((summary.work_pending, summary.unobserved_scopes), (0, 0));
        assert!(store.claim(&sweep, 200, 20).await?.is_none());
        let (completed, ended_at) = freshness(pool, &sweep).await?;
        let outcomes: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT outcome,detail,observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1",
        )
        .bind(sweep.as_str())
        .fetch_all(pool)
        .await?;
        assert_eq!(completed, 1);
        assert!(ended_at > 0);
        assert_eq!(
            outcomes,
            vec![
                (
                    "unobserved".into(),
                    WorkSpec::REGION_UNAVAILABLE_DETAIL.into(),
                    ended_at
                );
                2
            ]
        );
    }
    assert_eq!(misses(pool).await?, Some(0));
    Ok(())
}

fn unavailable_roots(name: &str) -> TestResult<[WorkSpec; 2]> {
    let mut first = work(name, None)?;
    let scope = first.scope();
    let other_region = ScopeKey::new(
        scope.account().clone(),
        Region::parse("us-west-2")?,
        scope.service().clone(),
        scope.operation().clone(),
        None,
    )?;
    let mut second = WorkSpec::new(first.sweep().clone(), other_region, None, Vec::new())?;
    first.mark_region_unavailable();
    second.mark_region_unavailable();
    Ok([first, second])
}

async fn start(store: &PgStore, name: &str) -> TestResult<SweepId> {
    let root = work(name, None)?;
    let sweep = root.sweep().clone();
    store
        .create_sweep_manifest(&sweep, root.scope().account().as_str())
        .await?;
    store.seed_works(&[root]).await?;
    Ok(sweep)
}

async fn start_retirement(store: &PgStore, name: &str) -> TestResult<SweepId> {
    let root = work(name, None)?;
    let sweep = root.sweep().clone();
    create_planned_manifest(store, &[root.clone()]).await?;
    store.seed_works(&[root]).await?;
    Ok(sweep)
}

async fn freshness(pool: &PgPool, sweep: &SweepId) -> TestResult<(i64, i64)> {
    Ok(
        sqlx::query_as("SELECT completed,ended_at FROM inventory.sweeps WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(pool)
            .await?,
    )
}

async fn misses(pool: &PgPool) -> TestResult<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT missing_complete FROM inventory.resource_scopes WHERE id='retired'",
    )
    .fetch_optional(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_complete_scope_retires_after_drain_even_with_an_unrelated_partial_scope() -> TestResult {
    run(async |store, pool, _| mixed_authority_retirement(store, pool, false).await).await?;
    run(async |store, pool, _| mixed_authority_retirement(store, pool, true).await).await
}

async fn mixed_authority_retirement(
    store: &PgStore,
    pool: &PgPool,
    partial_first: bool,
) -> TestResult {
    let both = |name| -> TestResult<[WorkSpec; 2]> {
        let east = work(name, None)?;
        let scope = east.scope();
        let west = ScopeKey::new(
            scope.account().clone(),
            Region::parse("us-west-2")?,
            scope.service().clone(),
            scope.operation().clone(),
            None,
        )?;
        let west = WorkSpec::new(east.sweep().clone(), west, None, Vec::new())?;
        Ok([east, west])
    };
    let observed = seed_roots(store, &both("observed-both")?).await?;
    let [east, west] = distinct_regional_leases(store, &observed).await?;
    let east_row = observation("east-retire", [], Exclusions::none())?;
    let west_row = observation("west-retain", [], Exclusions::none())?;
    let mut west_key = west_row.key().clone();
    west_key.region = Region::parse("us-west-2")?;
    let west_row = inventory_core::inventory::Observation::new(
        west_key,
        west_row.record().clone(),
        &Exclusions::none(),
        None,
    )?;
    store
        .commit_page(terminal_page(east, vec![east_row], 101))
        .await?;
    store
        .commit_page(terminal_page(west, vec![west_row], 102))
        .await?;

    let once = start_retirement(store, "mixed-first-miss").await?;
    let missing = store
        .claim(&once, 200, 60_000)
        .await?
        .ok_or("missing east lease")?;
    store
        .commit_page(terminal_page(missing, Vec::new(), 201))
        .await?;

    let pending = mixed_rows(pool).await?;
    assert_eq!(
        pending,
        vec![
            (
                "east-retire".into(),
                1,
                "observed-both".into(),
                "mixed-first-miss".into(),
                201
            ),
            (
                "west-retain".into(),
                0,
                "observed-both".into(),
                "".into(),
                102
            ),
        ]
    );

    let mixed = seed_roots(store, &both("mixed-second-miss")?).await?;
    let [east, west] = distinct_regional_leases(store, &mixed).await?;
    let order = if partial_first {
        [west, east]
    } else {
        [east, west]
    };
    for (index, lease) in order.into_iter().enumerate() {
        let result = if lease.scope().region().as_str() == "us-west-2" {
            store
                .finish_scope(
                    lease,
                    inventory_core::inventory::ScopeOutcome::Partial,
                    301,
                    Some("fixture partial"),
                )
                .await?
        } else {
            store
                .commit_page(terminal_page(lease, Vec::new(), 301))
                .await?
                .stats
        };
        let summary = store.sweep_summary(&mixed).await?;
        assert_eq!(freshness(pool, &mixed).await?, (0, 0));
        if index == 0 {
            assert_eq!(result.resources_deleted, 0);
            assert_eq!(summary.work_pending, 1);
            assert_eq!(mixed_rows(pool).await?, pending);
        } else {
            assert_eq!(result.resources_deleted, 1);
            assert_eq!(summary.work_pending, 0);
        }
    }
    assert_eq!(
        mixed_rows(pool).await?.as_slice(),
        pending.get(1..).ok_or("missing west row")?
    );
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM inventory.resources ORDER BY id")
        .fetch_all(pool)
        .await?;
    assert_eq!(ids, ["west-retain"]);
    let outcomes: Vec<String> = sqlx::query_scalar(
        "SELECT outcome FROM inventory.scope_outcomes WHERE sweep_id=$1 ORDER BY outcome",
    )
    .bind(mixed.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(outcomes, ["complete", "partial"]);
    Ok(())
}

async fn seed_roots(store: &PgStore, roots: &[WorkSpec; 2]) -> TestResult<SweepId> {
    let [east, _] = roots;
    let sweep = east.sweep().clone();
    create_planned_manifest(store, roots).await?;
    store.seed_works(roots).await?;
    Ok(sweep)
}

async fn distinct_regional_leases(
    store: &PgStore,
    sweep: &SweepId,
) -> TestResult<[inventory_engine::inventory::WorkLease; 2]> {
    let mut leases = store.claim_batch(sweep, 100, 60_000, 2).await?;
    leases.sort_by(|a, b| a.scope().region().as_str().cmp(b.scope().region().as_str()));
    let [east, west] = <[_; 2]>::try_from(leases).map_err(|_| "expected two leases")?;
    assert_eq!(east.scope().region().as_str(), "us-east-1");
    assert_eq!(west.scope().region().as_str(), "us-west-2");
    Ok([east, west])
}

type DurableScope = (String, i64, String, String, i64);

async fn mixed_rows(pool: &PgPool) -> TestResult<Vec<DurableScope>> {
    Ok(sqlx::query_as(
        "SELECT id,missing_complete,observed_sweep,completed_sweep,last_seen
         FROM inventory.resource_scopes ORDER BY id",
    )
    .fetch_all(pool)
    .await?)
}
