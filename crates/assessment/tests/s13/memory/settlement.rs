use super::{
    CHILD_BINDINGS, FIRST_DIGEST, QUEUE_BYTES, QUEUE_SCOPES, QUEUE_TOKENS, SECOND_DIGEST,
    TestResult, continuation, memory, observation, scope, terminal_page,
};
use inventory_core::inventory::page_charge::PageChargeError;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::{
    ChangeStats, CommitResult, DatabaseUrl, InventoryStore, MemorySweep, MemorySweepLimits,
    MemoryTrace, PgStore, PgWriteConfig, ProjectionStore, SchemaRegistry, StageLimits, StoreError,
    SweepId, SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, SweepSummary,
    WorkCommit, WorkLease, WorkSpec, last_completed_sweep,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[path = "settlement/malformed_partial.rs"]
mod malformed_partial;

#[tokio::test]
async fn populated_queue_rejection_discards_stage_and_preserves_child_for_retry() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-continuation".to_owned())?;
    let store = memory(&account, registry)?;
    let [child, root] =
        first_page_successors(&store, &account, &sweep, ColdStart::Root, None).await?;
    let resolved_root = empty_page_successor(&store, &sweep, root).await?;
    commit_repeat(&store, &account, resolved_root).await?;
    assert_eq!(
        store.sweep_summary(&sweep).await?,
        SweepSummary {
            partial_scopes: 1,
            resources_observed: 2,
            work_pending: 1,
            ..SweepSummary::default()
        }
    );

    let child_scope = scope(&account, "ListThings0")?;
    let rejected_child_scope = scope(&account, "ListThings2")?;
    let page = continuation(
        child,
        1_500,
        b"child-next",
        FIRST_DIGEST,
        Some(observation(
            &account,
            "AWS::Example::Kind0",
            "rejected-page",
        )?),
        Some(WorkSpec::new(
            sweep.clone(),
            rejected_child_scope,
            None,
            Vec::new(),
        )?),
    );
    assert_eq!(page.observations.len(), 1);
    assert_eq!(page.children.len(), 1);
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::Invalid(
            "memory queue token history limit exceeded"
        ))
    ));
    assert!(matches!(
        store.sweep_summary(&sweep).await,
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    assert!(store.claim_batch(&sweep, 6_199, 5_000, 4).await?.is_empty());
    let [retry]: [WorkLease; 1] = store
        .claim_batch(&sweep, 6_200, 5_000, 4)
        .await?
        .try_into()
        .map_err(|_| "expected only the original child to be retryable")?;
    assert_eq!(retry.scope(), &child_scope);
    assert_eq!(retry.generation(), 2);
    assert_eq!(retry.token(), Some(b"child-start".as_slice()));
    assert_eq!(retry.bindings(), CHILD_BINDINGS);
    assert!(matches!(
        store.freeze(),
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    Ok(())
}

#[tokio::test]
async fn malformed_populated_page_preserves_retained_continuation_and_child() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-malformed-page".to_owned())?;
    let store = memory(&account, registry)?;
    let root_scope = scope(&account, "ListThings1")?;
    let child_scope = scope(&account, "ListThings0")?;
    let root_work = WorkSpec::new(sweep.clone(), root_scope.clone(), None, Vec::new())?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root_work]).await?;
    let root = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("seeded root was not claimable")?;
    let child = WorkSpec::new(
        sweep.clone(),
        child_scope.clone(),
        Some(b"child-start".to_vec()),
        CHILD_BINDINGS.to_vec(),
    )?;
    let (accepted, retained) = store
        .commit_page_keeping(
            continuation(
                root,
                1_100,
                b"root-next",
                FIRST_DIGEST,
                Some(observation(
                    &account,
                    "AWS::Example::Kind1",
                    "accepted-page",
                )?),
                Some(child),
            ),
            5_000,
        )
        .await?;
    assert_eq!(
        accepted,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    let resolved_retained = retained.ok_or("accepted page did not retain its continuation")?;
    assert_eq!(resolved_retained.scope(), &root_scope);
    assert_eq!(resolved_retained.token(), Some(b"root-next".as_slice()));
    let accepted_summary = SweepSummary {
        resources_observed: 1,
        work_pending: 2,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    let mut malformed = continuation(
        resolved_retained.clone(),
        1_200,
        b"ignored-next",
        SECOND_DIGEST,
        Some(observation(
            &account,
            "AWS::Example::Kind1",
            "rejected-page",
        )?),
        None,
    );
    let mut token_only = continuation(
        resolved_retained.clone(),
        1_200,
        b"token-only-next",
        SECOND_DIGEST,
        Some(observation(
            &account,
            "AWS::Example::Kind1",
            "rejected-token-only",
        )?),
        None,
    );
    token_only.continuation_digest = None;
    assert!(matches!(
        store.commit_page(token_only).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Continuation
        )))
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    let mut digest_only = continuation(
        resolved_retained.clone(),
        1_200,
        b"digest-only-next",
        SECOND_DIGEST,
        Some(observation(
            &account,
            "AWS::Example::Kind1",
            "rejected-digest-only",
        )?),
        None,
    );
    digest_only.next_token = None;
    assert!(matches!(
        store.commit_page(digest_only).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Continuation
        )))
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    malformed.next_token = None;
    malformed.continuation_digest = None;
    assert!(matches!(
        store.commit_page(malformed).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Continuation
        )))
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    let (continued, inner_retained) = store
        .commit_page_keeping(
            continuation(
                resolved_retained,
                1_300,
                b"root-next-again",
                SECOND_DIGEST,
                Some(observation(
                    &account,
                    "AWS::Example::Kind1",
                    "continued-page",
                )?),
                None,
            ),
            5_000,
        )
        .await?;
    assert_eq!(
        continued,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    let retained_token = inner_retained.ok_or("fresh continuation was not retained")?;
    assert_eq!(retained_token.token(), Some(b"root-next-again".as_slice()));
    assert_eq!(
        store.sweep_summary(&sweep).await?,
        SweepSummary {
            resources_observed: 2,
            work_pending: 2,
            ..SweepSummary::default()
        }
    );
    let next_child = store
        .claim(&sweep, 1_300, 5_000)
        .await?
        .ok_or("child from accepted page was not claimable")?;
    assert_eq!(next_child.scope(), &child_scope);
    assert_eq!(next_child.generation(), 1);
    assert_eq!(next_child.token(), Some(b"child-start".as_slice()));
    assert_eq!(next_child.bindings(), CHILD_BINDINGS);
    Ok(())
}

#[tokio::test]
async fn partial_successor_rejects_terminal_completion_without_mutation() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-partial-successor".to_owned())?;
    let store = memory(&account, registry)?;
    let root_scope = scope(&account, "ListThings1")?;
    let root = WorkSpec::new(sweep.clone(), root_scope.clone(), None, Vec::new())?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root]).await?;

    let initial = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("seeded root was not claimable")?;
    let cursor = partial_sweep_cursor()?;
    let (accepted, retained) = store
        .commit_page_keeping(
            continuation(
                initial,
                1_100,
                &cursor,
                FIRST_DIGEST,
                Some(observation(
                    &account,
                    "AWS::Example::Kind1",
                    "accepted-partial-page",
                )?),
                None,
            ),
            5_000,
        )
        .await?;
    assert_eq!(
        accepted,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    let resolved_retained = retained.ok_or("accepted page did not retain its partial successor")?;
    assert_eq!(resolved_retained.scope(), &root_scope);
    assert_eq!(resolved_retained.generation(), 1);
    assert_eq!(resolved_retained.token(), Some(cursor.as_slice()));
    let accepted_summary = SweepSummary {
        resources_observed: 1,
        work_pending: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    assert!(matches!(
        store
            .commit_page(terminal_page(
                resolved_retained.clone(),
                1_200,
                Some(observation(
                    &account,
                    "AWS::Example::Kind1",
                    "rejected-terminal-page",
                )?),
            ))
            .await,
        Err(StoreError::StaleLease)
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);
    assert!(store.claim_batch(&sweep, 1_200, 5_000, 4).await?.is_empty());
    assert!(matches!(
        store
            .finish_scope(
                resolved_retained.clone(),
                ScopeOutcome::Complete,
                1_200,
                None,
            )
            .await,
        Err(StoreError::StaleLease)
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);
    assert!(store.claim_batch(&sweep, 1_200, 5_000, 4).await?.is_empty());

    assert_eq!(
        store
            .finish_scope(resolved_retained, ScopeOutcome::Partial, 1_200, None)
            .await?,
        ChangeStats::default()
    );
    let settled_summary = SweepSummary {
        partial_scopes: 1,
        resources_observed: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, settled_summary);
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), settled_summary);
    let [WorkCommit::Page(page_accepted), WorkCommit::Finish(settled)] = trace.work() else {
        return Err("expected only the accepted page and fresh partial settlement".into());
    };
    assert_eq!(page_accepted.page.observations.len(), 1);
    assert_eq!(
        page_accepted.page.observations[0].key().id.as_str(),
        "accepted-partial-page"
    );
    assert_eq!(
        page_accepted.page.next_token.as_deref(),
        Some(cursor.as_slice())
    );
    assert_eq!(page_accepted.page.continuation_digest, Some(FIRST_DIGEST));
    assert!(!page_accepted.page.done);
    assert_eq!(settled.lease.scope(), &root_scope);
    assert_eq!(settled.lease.generation(), 1);
    assert_eq!(settled.lease.token(), Some(cursor.as_slice()));
    assert_eq!(settled.outcome, ScopeOutcome::Partial);
    assert_eq!(settled.observed_at_ms, 1_200);
    Ok(())
}

#[derive(Clone, Copy)]
enum ColdStart {
    Root,
    Child,
}

#[tokio::test]
async fn cancellation_after_populated_page_rejects_successor_and_discards_trace() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    assert_cancelled_retry_order(registry.clone(), ColdStart::Root).await?;
    assert_cancelled_retry_order(registry, ColdStart::Child).await
}

async fn assert_cancelled_retry_order(
    registry: SchemaRegistry,
    cold_start: ColdStart,
) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-cancelled".to_owned())?;
    let work_limit = NonZeroUsize::new(QUEUE_SCOPES).ok_or("zero work limit")?;
    let byte_limit = NonZeroUsize::new(QUEUE_BYTES).ok_or("zero byte limit")?;
    let cancel = CancellationToken::new();
    let store = MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes: work_limit,
            queue_tokens: NonZeroUsize::new(QUEUE_TOKENS).ok_or("zero token limit")?,
            queue_bytes: byte_limit,
            stage: StageLimits {
                items: NonZeroUsize::new(2).ok_or("zero stage item limit")?,
                payload_bytes: byte_limit,
            },
            seed_items: work_limit,
            seed_bytes: byte_limit,
        },
        cancel.clone(),
    );
    let [_, root] = first_page_successors(&store, &account, &sweep, cold_start, None).await?;

    cancel.cancel();
    assert!(matches!(
        store.commit_page(terminal_page(root, 1_300, None)).await,
        Err(StoreError::Invalid("memory sweep stage was cancelled"))
    ));
    assert!(matches!(
        store.sweep_summary(&sweep).await,
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    assert!(store.claim_batch(&sweep, 6_199, 5_000, 4).await?.is_empty());
    let root_retry = (
        "ListThings1",
        3,
        Some(b"root-next".as_slice()),
        b"\xa0".as_slice(),
    );
    let child_retry = (
        "ListThings0",
        2,
        Some(b"child-start".as_slice()),
        CHILD_BINDINGS,
    );
    let expected_order = match cold_start {
        ColdStart::Root => [root_retry, child_retry],
        ColdStart::Child => [child_retry, root_retry],
    };
    for expected in expected_order {
        let retry = store
            .claim(&sweep, 6_200, 5_000)
            .await?
            .ok_or("expected another expired lease to be claimable")?;
        assert_eq!(
            (
                retry.scope().operation().as_str(),
                retry.generation(),
                retry.token(),
                retry.bindings(),
            ),
            expected
        );
    }
    assert!(store.claim(&sweep, 6_200, 5_000).await?.is_none());
    assert!(matches!(
        store.freeze(),
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    Ok(())
}

#[derive(Clone, Copy)]
enum RootSettlement {
    Complete,
    Repeated,
}

#[tokio::test]
async fn drained_memory_traces_distinguish_terminal_page_from_repeat() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-settlement".to_owned())?;
    settled_trace(
        registry.clone(),
        &account,
        &sweep,
        RootSettlement::Complete,
        None,
    )
    .await?;
    settled_trace(registry, &account, &sweep, RootSettlement::Repeated, None).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for a disposable PostgreSQL 18+ database"]
async fn memory_shadow_publishes_complete_trace_but_rejects_intact_partial_trace() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        let url = DatabaseUrl::parse(database.url())?;
        let (registry, _) = super::super::postgres_support::registry(3, None)?;
        let store = PgStore::create_fresh(&url, registry.clone(), PgWriteConfig::new(2)?).await?;
        let result = compare_publication(&store, database.url(), registry).await;
        store.close().await;
        result
    })
    .await;
    let cleanup = database.finish().await;
    result??;
    cleanup?;
    Ok(())
}

async fn compare_publication(
    store: &PgStore,
    fixture_url: &str,
    registry: SchemaRegistry,
) -> TestResult {
    let accepted_account = AccountId::parse("123456789012")?;
    let rejected_account = AccountId::parse("123456789013")?;
    let accepted_sweep = SweepId::new("s13-memory-publish-complete".to_owned())?;
    let rejected_sweep = SweepId::new("s13-memory-publish-partial".to_owned())?;
    let complete = settled_trace(
        registry.clone(),
        &accepted_account,
        &accepted_sweep,
        RootSettlement::Complete,
        None,
    )
    .await?;
    let partial = settled_trace(
        registry.clone(),
        &rejected_account,
        &rejected_sweep,
        RootSettlement::Repeated,
        None,
    )
    .await?;
    let mut fixture = PgConnection::connect(fixture_url).await?;
    let accepted_summary = complete.summary();
    let complete_sweep = complete.sweep().clone();
    let stats = store.publish_memory_shadow(complete).await?;
    assert_eq!(stats.resources_inserted, 2);
    let plan_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.sweep_plans WHERE sweep_id=$1")
            .bind(complete_sweep.as_str())
            .fetch_one(&mut fixture)
            .await?;
    let retained_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.retained_sweeps WHERE sweep_id=$1")
            .bind(complete_sweep.as_str())
            .fetch_one(&mut fixture)
            .await?;
    assert_eq!(plan_count, 0);
    assert_eq!(retained_count, 0);
    assert_eq!(
        store.sweep_summary(&accepted_sweep).await?,
        accepted_summary
    );
    let pending = store.drain_projection(3).await?;
    assert_eq!(pending.len(), 2);
    assert!(matches!(
        store.publish_memory_shadow(partial).await,
        Err(StoreError::Invalid(
            "memory shadow requires complete collection"
        ))
    ));
    assert_eq!(store.drain_projection(3).await?, pending);
    assert_rejected_publication(store, &mut fixture, &rejected_account, &rejected_sweep).await?;
    reject_replay_time_repeat(store, &mut fixture, registry).await?;
    assert_eq!(store.drain_projection(3).await?, pending);
    assert_eq!(
        store.sweep_summary(&accepted_sweep).await?,
        accepted_summary
    );
    let completed = last_completed_sweep(store, accepted_account.as_str())
        .await?
        .ok_or("accepted trace was not marked complete")?;
    assert_eq!(completed.sweep_id, accepted_sweep.as_str());
    fixture.close().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for a disposable PostgreSQL 18+ database"]
async fn memory_shadow_publishes_selected_plan_without_full_authority() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        let url = DatabaseUrl::parse(database.url())?;
        let (registry, _) = super::super::postgres_support::registry(3, None)?;
        let store = PgStore::create_fresh(&url, registry.clone(), PgWriteConfig::new(2)?).await?;
        let pool = sqlx::PgPool::connect(database.url()).await?;
        let result = publish_selected_plan(&store, &pool, registry).await;
        pool.close().await;
        store.close().await;
        result
    })
    .await;
    let cleanup = database.finish().await;
    result??;
    cleanup?;
    Ok(())
}

async fn publish_selected_plan(
    store: &PgStore,
    pool: &sqlx::PgPool,
    registry: SchemaRegistry,
) -> TestResult {
    let account = AccountId::parse("123456789015")?;
    let sweep = SweepId::new("s13-memory-publish-selected-cn".to_owned())?;
    let root = scope(&account, "ListThings1")?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::AwsCn,
        Vec::new(),
        &["example".to_owned()],
    )?;
    let plan = SweepPlan::new(selection, *registry.digest(), [&root])?;
    let trace = settled_trace(
        registry,
        &account,
        &sweep,
        RootSettlement::Complete,
        Some(plan),
    )
    .await?;
    let stats = store.publish_memory_shadow(trace).await?;
    assert_eq!(stats.resources_inserted, 2);
    let (mode, status, partition): (String, String, String) = sqlx::query_as(
        "SELECT selection_mode,status,partition FROM inventory.retained_sweeps WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(pool)
    .await?;
    assert_eq!(
        (mode.as_str(), status.as_str(), partition.as_str()),
        ("selected", "selected", "aws-cn")
    );
    let (scope_count, promoted_scopes): (i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER (WHERE missing_complete<>0) \
         FROM inventory.resource_scopes WHERE account=$1",
    )
    .bind(account.as_str())
    .fetch_one(pool)
    .await?;
    assert_eq!((scope_count, promoted_scopes), (2, 0));
    Ok(())
}

async fn reject_replay_time_repeat(
    store: &PgStore,
    fixture: &mut PgConnection,
    registry: SchemaRegistry,
) -> TestResult {
    let account = AccountId::parse("123456789014")?;
    let sweep = SweepId::new("s13-memory-publish-replay-repeat".to_owned())?;
    let complete =
        settled_trace(registry, &account, &sweep, RootSettlement::Complete, None).await?;
    sqlx::raw_sql(
        "CREATE FUNCTION inventory.seed_replay_digest() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            INSERT INTO inventory.work_tokens(sweep_id, scope_key, digest)
            VALUES (NEW.sweep_id, NEW.scope_key, decode(repeat('02', 32), 'hex'));
            RETURN NEW;
        END;
        $$;
        CREATE TRIGGER seed_replay_digest AFTER INSERT ON inventory.work_tokens
        FOR EACH ROW WHEN (NEW.sweep_id = 's13-memory-publish-replay-repeat'
            AND NEW.digest = decode(repeat('01', 32), 'hex'))
        EXECUTE FUNCTION inventory.seed_replay_digest();",
    )
    .execute(&mut *fixture)
    .await?;
    let result = store.publish_memory_shadow(complete).await;
    assert!(
        matches!(
            &result,
            Err(StoreError::Invalid(
                "memory shadow missing result or repeated cursor"
            ))
        ),
        "{result:?}"
    );
    assert_rejected_publication(store, fixture, &account, &sweep).await
}

async fn assert_rejected_publication(
    store: &PgStore,
    fixture: &mut PgConnection,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    let (inventory_exists, queue_exists): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS(SELECT FROM inventory.resources WHERE account=$1),
            EXISTS(SELECT FROM inventory.work_queue WHERE sweep_id=$2)
            OR EXISTS(SELECT FROM inventory.work_tokens WHERE sweep_id=$2)
            OR EXISTS(SELECT FROM inventory.scope_outcomes WHERE sweep_id=$2)",
    )
    .bind(account.as_str())
    .bind(sweep.as_str())
    .fetch_one(fixture)
    .await?;
    assert_eq!(
        (inventory_exists, queue_exists),
        (false, false),
        "{}",
        sweep.as_str()
    );
    assert_eq!(store.sweep_manifest_account(sweep).await?, None);
    assert_eq!(store.sweep_summary(sweep).await?, SweepSummary::default());
    store.validate_memory_shadow_account(account).await?;
    Ok(())
}

async fn settled_trace(
    registry: SchemaRegistry,
    account: &AccountId,
    sweep: &SweepId,
    settlement: RootSettlement,
    plan: Option<SweepPlan>,
) -> TestResult<MemoryTrace> {
    let store = memory(account, registry)?;
    let [child, root] =
        first_page_successors(&store, account, sweep, ColdStart::Root, plan.as_ref()).await?;
    let resolved_root = empty_page_successor(&store, sweep, root).await?;
    let (root_complete, root_partial, total_complete) = match settlement {
        RootSettlement::Complete => {
            let observation = observation(account, "AWS::Example::Kind1", "last-root-page")?;
            commit_terminal(&store, resolved_root, 1_400, Some(observation)).await?;
            (1, 0, 2)
        }
        RootSettlement::Repeated => {
            commit_repeat(&store, account, resolved_root).await?;
            (0, 1, 1)
        }
    };
    let before_child = SweepSummary {
        complete_scopes: root_complete,
        partial_scopes: root_partial,
        resources_observed: 2,
        work_pending: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(sweep).await?, before_child);
    commit_terminal(&store, child, 1_500, None).await?;
    let expected = SweepSummary {
        complete_scopes: total_complete,
        work_pending: 0,
        ..before_child
    };
    assert_eq!(store.sweep_summary(sweep).await?, expected);
    assert!(store.claim_batch(sweep, 1_500, 5_000, 4).await?.is_empty());
    assert!(store.claim_batch(sweep, 12_000, 5_000, 4).await?.is_empty());
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), expected);
    assert_trace_order(&trace, settlement)?;
    Ok(trace)
}

fn assert_trace_order(trace: &MemoryTrace, settlement: RootSettlement) -> TestResult {
    let [
        WorkCommit::Page(first),
        WorkCommit::Page(empty),
        WorkCommit::Page(root_end),
        WorkCommit::Page(child_end),
    ] = trace.work()
    else {
        return Err("expected exactly four staged pages".into());
    };
    assert_eq!(
        [first, empty, root_end, child_end].map(|item| (
            item.page.lease.scope().operation().as_str(),
            item.page.lease.generation(),
            item.page.lease.token(),
        )),
        [
            ("ListThings1", 1, None),
            ("ListThings1", 2, Some(b"root-next".as_slice())),
            ("ListThings1", 3, Some(b"root-next-again".as_slice())),
            ("ListThings0", 1, Some(b"child-start".as_slice())),
        ]
    );
    let ([accepted], [settled]) = (
        first.page.observations.as_slice(),
        root_end.page.observations.as_slice(),
    ) else {
        return Err("expected one observation on each populated root page".into());
    };
    assert_eq!(accepted.key().id.as_str(), "accepted-page");
    assert_eq!(settled.key().id.as_str(), "last-root-page");
    assert!(empty.page.observations.is_empty());
    assert_eq!(
        root_end.page.done,
        matches!(settlement, RootSettlement::Complete)
    );
    assert_eq!(child_end.keep_ms, Some(5_000));
    assert!(child_end.page.done);
    assert!(child_end.page.children.is_empty());
    assert!(child_end.page.next_token.is_none());
    assert!(child_end.page.continuation_digest.is_none());
    Ok(())
}

async fn first_page_successors(
    store: &MemorySweep,
    account: &AccountId,
    sweep: &SweepId,
    cold_start: ColdStart,
    plan: Option<&SweepPlan>,
) -> TestResult<[WorkLease; 2]> {
    let root = scope(account, "ListThings1")?;
    let child_scope = scope(account, "ListThings0")?;
    let mut seed = WorkSpec::new(sweep.clone(), root.clone(), None, Vec::new())?;
    if matches!(cold_start, ColdStart::Root) {
        seed.prioritize_cold_start();
    }
    if let Some(present_plan) = plan {
        store
            .create_sweep_manifest_with_plan(sweep, account, present_plan)
            .await?;
    } else {
        store.create_sweep_manifest(sweep, account).await?;
    }
    store.seed_works(&[seed]).await?;

    let initial = store
        .claim(sweep, 1_000, 5_000)
        .await?
        .ok_or("seeded root was not claimable")?;
    assert_eq!(initial.scope(), &root);
    assert_eq!(initial.generation(), 1);
    assert_eq!(initial.token(), None);
    let mut child = WorkSpec::new(
        sweep.clone(),
        child_scope.clone(),
        Some(b"child-start".to_vec()),
        CHILD_BINDINGS.to_vec(),
    )?;
    if matches!(cold_start, ColdStart::Child) {
        child.prioritize_cold_start();
    }
    let first = store
        .commit_page(continuation(
            initial,
            1_100,
            b"root-next",
            FIRST_DIGEST,
            Some(observation(
                account,
                "AWS::Example::Kind1",
                "accepted-page",
            )?),
            Some(child),
        ))
        .await?;
    assert_eq!(
        first,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    assert_eq!(
        store.sweep_summary(sweep).await?,
        SweepSummary {
            resources_observed: 1,
            work_pending: 2,
            ..SweepSummary::default()
        }
    );

    let next_first = store
        .claim(sweep, 1_200, 5_000)
        .await?
        .ok_or("expected the prioritized successor to be claimable")?;
    let remaining = store
        .claim(sweep, 1_200, 5_000)
        .await?
        .ok_or("expected the other successor to remain claimable")?;
    let (root_lease, child_lease) = match cold_start {
        ColdStart::Root => (next_first, remaining),
        ColdStart::Child => (remaining, next_first),
    };
    assert_eq!(root_lease.scope(), &root);
    assert_eq!(root_lease.generation(), 2);
    assert_eq!(root_lease.token(), Some(b"root-next".as_slice()));
    assert_eq!(child_lease.scope(), &child_scope);
    assert_eq!(child_lease.generation(), 1);
    assert_eq!(child_lease.token(), Some(b"child-start".as_slice()));
    assert_eq!(child_lease.bindings(), CHILD_BINDINGS);
    Ok([child_lease, root_lease])
}

async fn empty_page_successor(
    store: &MemorySweep,
    sweep: &SweepId,
    root_lease: WorkLease,
) -> TestResult<WorkLease> {
    let second = store
        .commit_page(continuation(
            root_lease,
            1_300,
            b"root-next-again",
            SECOND_DIGEST,
            None,
            None,
        ))
        .await?;
    assert_eq!(
        second,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(2),
            repeated_token: false,
        }
    );
    let next_root_lease = store
        .claim(sweep, 1_300, 5_000)
        .await?
        .ok_or("empty page did not leave its successor claimable")?;
    assert_eq!(next_root_lease.scope().operation().as_str(), "ListThings1");
    assert_eq!(next_root_lease.generation(), 3);
    assert_eq!(next_root_lease.token(), Some(b"root-next-again".as_slice()));
    Ok(next_root_lease)
}

async fn commit_repeat(store: &MemorySweep, account: &AccountId, root: WorkLease) -> TestResult {
    let repeated = store
        .commit_page(continuation(
            root,
            1_400,
            b"ignored-next",
            FIRST_DIGEST,
            Some(observation(
                account,
                "AWS::Example::Kind1",
                "last-root-page",
            )?),
            None,
        ))
        .await?;
    assert_eq!(
        repeated,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: None,
            repeated_token: true,
        }
    );
    Ok(())
}

fn partial_sweep_cursor() -> TestResult<Vec<u8>> {
    let current = Record::from_bytes(vec![0xa0])?;
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(65_530)?), Value::Int(2)),
        (
            Key::Field(FieldId::new(65_532)?),
            Value::Bytes(current.into_bytes()),
        ),
        (Key::Field(FieldId::new(65_533)?), Value::Bool(true)),
    ])))?
    .into_bytes())
}

async fn commit_terminal(
    store: &MemorySweep,
    lease: WorkLease,
    observed_at_ms: i64,
    observation: Option<inventory_core::inventory::Observation>,
) -> TestResult {
    let (result, kept) = store
        .commit_page_keeping(terminal_page(lease, observed_at_ms, observation), 5_000)
        .await?;
    assert_eq!(
        result,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: None,
            repeated_token: false,
        }
    );
    assert!(kept.is_none());
    Ok(())
}
