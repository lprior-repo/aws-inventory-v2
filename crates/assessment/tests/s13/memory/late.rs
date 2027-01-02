use super::{
    CHILD_BINDINGS, FIRST_DIGEST, SECOND_DIGEST, TestResult, continuation, memory, observation,
    scope, terminal_page, with_parity_databases,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, ScopeKey, ScopeOutcome},
    record::ContentHash,
};
use inventory_engine::inventory::WorkContextError;
use inventory_engine::inventory::{
    ChangeStats, DatabaseUrl, InventoryStore, PgStore, PgWriteConfig, SchemaRegistry, StoreError,
    SweepId, SweepSummary, WorkLease, WorkSpec, decode_scope_key, last_completed_sweep,
};
use sqlx::{Connection, PgConnection, Row, postgres::PgRow};

const FIRST_TOKEN: &[u8] = b"first-seed";
const RETRY_TOKEN: &[u8] = b"conflicting-retry";
const RETRY_BINDINGS: &[u8] = b"\xa1\x04\x61y";
const NEXT: &[u8] = b"root-next";
const PREFIX_ID: &str = "late-seed-prefix";

fn complete_summary() -> SweepSummary {
    SweepSummary {
        complete_scopes: 3,
        resources_observed: 1,
        ..SweepSummary::default()
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn normal_writer_and_memory_replay_match_after_durable_reopen_with_late_seeds() -> TestResult
{
    let account = AccountId::parse("123456789021")?;
    let sweep = SweepId::new("s13-late-seed-parity".into())?;
    let excluded_account = AccountId::parse("123456789022")?;
    let excluded_sweep = SweepId::new("s13-excluded-seed-parity".into())?;
    let renewal_account = AccountId::parse("123456789023")?;
    let renewal_sweep = SweepId::new("s13-retained-renewal-parity".into())?;
    let seeds = LateSeeds::new(&account, &sweep)?;
    let excluded = ExcludedSeeds::new(&excluded_account, &excluded_sweep)?;
    let renewal = RenewalSeeds::new(&renewal_account, &renewal_sweep)?;
    with_parity_databases(async |normal_fixture, replay_fixture| {
        compare(normal_fixture, replay_fixture, &seeds, &excluded, &renewal).await
    })
    .await
}

async fn compare(
    normal_fixture: &str,
    replay_fixture: &str,
    seeds: &LateSeeds,
    excluded: &ExcludedSeeds,
    renewal: &RenewalSeeds,
) -> TestResult {
    let (registry, bytes) = super::super::postgres_support::registry(3, None)?;
    let config = PgWriteConfig::new(2)?;
    let normal_url = DatabaseUrl::parse(normal_fixture)?;
    let replay_url = DatabaseUrl::parse(replay_fixture)?;
    let normal = PgStore::create_fresh(&normal_url, registry.clone(), config).await?;
    let replay = PgStore::create_fresh(&replay_url, registry.clone(), config).await?;

    let normal_stale_lease = collect_late(&normal, seeds).await?;
    collect_excluded(&normal, excluded).await?;
    let normal_renewal = collect_retained_renewal(&normal, normal_fixture, renewal).await?;

    let replay_stale_lease = publish_late(&replay, registry.clone(), seeds).await?;
    publish_excluded(&replay, registry.clone(), excluded).await?;
    let replay_renewal = publish_retained_renewal(&replay, registry, renewal).await?;
    normal.close().await;
    replay.close().await;

    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    for (fixture, url, stale_lease, renewal_result) in [
        (
            normal_fixture,
            &normal_url,
            &normal_stale_lease,
            normal_renewal,
        ),
        (
            replay_fixture,
            &replay_url,
            &replay_stale_lease,
            replay_renewal,
        ),
    ] {
        let store = PgStore::open(url, config, &runtime).await?;
        let mut connection = PgConnection::connect(fixture).await?;
        assert_late_reopened(&store, &mut connection, seeds, stale_lease).await?;
        assert_excluded_reopened(&store, &mut connection, excluded).await?;
        assert_retained_renewal_reopened(&mut connection, renewal, renewal_result).await?;
        connection.close().await?;
        store.close().await;
    }
    Ok(())
}

async fn publish_late(
    store: &PgStore,
    registry: SchemaRegistry,
    seeds: &LateSeeds,
) -> TestResult<WorkLease> {
    let memory = memory(seeds.root.scope().account(), registry)?;
    let stale_lease = collect_late(&memory, seeds).await?;
    let trace = memory.freeze()?;
    assert_eq!(trace.summary(), complete_summary());
    let [initial, late, retry] = trace.seeds() else {
        return Err("expected exactly the initial, late, and successful retry seed batches".into());
    };
    assert_seed_batch(initial.work(), std::slice::from_ref(&seeds.root));
    assert_seed_batch(late.work(), &seeds.after_page);
    assert_seed_batch(retry.work(), std::slice::from_ref(seeds.retry()));
    let stats = store.publish_memory_shadow(trace).await?;
    assert_eq!(stats.resources_inserted, 1);
    Ok(stale_lease)
}

async fn publish_excluded(
    store: &PgStore,
    registry: SchemaRegistry,
    seeds: &ExcludedSeeds,
) -> TestResult {
    let memory = memory(seeds.first.scope().account(), registry)?;
    collect_excluded(&memory, seeds).await?;
    let trace = memory.freeze()?;
    assert_eq!(trace.summary(), SweepSummary::default());
    assert!(trace.work().is_empty());
    let [initial, retry] = trace.seeds() else {
        return Err("expected the excluded seed and runnable retry".into());
    };
    assert_seed_batch(initial.work(), std::slice::from_ref(&seeds.first));
    assert_seed_batch(retry.work(), std::slice::from_ref(&seeds.retry));
    assert_eq!(
        store.publish_memory_shadow(trace).await?,
        ChangeStats::default()
    );
    Ok(())
}

struct RenewalSeeds {
    root: WorkSpec,
}

impl RenewalSeeds {
    fn new(account: &AccountId, sweep: &SweepId) -> TestResult<Self> {
        Ok(Self {
            root: WorkSpec::new(
                sweep.clone(),
                scope(account, "ListThings0")?,
                None,
                Vec::new(),
            )?,
        })
    }
}

struct RenewalResult {
    old_deadline_ms: i64,
}

const INITIAL_LEASE_MS: i64 = 60_000;
const RENEWAL_LEASE_MS: i64 = 120_000;

async fn publish_retained_renewal(
    store: &PgStore,
    registry: SchemaRegistry,
    seeds: &RenewalSeeds,
) -> TestResult<RenewalResult> {
    let memory = memory(seeds.root.scope().account(), registry)?;
    let started_at_ms = unix_millis()?;
    let initial = start_retained_renewal(&memory, &seeds.root, started_at_ms).await?;
    let old_deadline_ms = started_at_ms
        .checked_add(INITIAL_LEASE_MS)
        .and_then(|deadline| deadline.checked_add(1))
        .ok_or("retained lease deadline overflow")?;
    let retained = retain_first_continuation(
        &memory,
        &seeds.root,
        initial,
        old_deadline_ms
            .checked_sub(2)
            .ok_or("retained lease deadline underflow")?,
    )
    .await?;
    let result = finish_retained_renewal(&memory, &seeds.root, retained, old_deadline_ms).await?;
    let trace = memory.freeze()?;
    assert_eq!(trace.summary(), retained_renewal_summary());
    assert_eq!(trace.work().len(), 3);
    assert_eq!(
        store.publish_memory_shadow(trace).await?,
        ChangeStats::default()
    );
    Ok(result)
}

async fn collect_retained_renewal(
    store: &PgStore,
    fixture: &str,
    seeds: &RenewalSeeds,
) -> TestResult<RenewalResult> {
    let started_at_ms = unix_millis()?;
    let initial = start_retained_renewal(store, &seeds.root, started_at_ms).await?;
    let initial_deadline = postgres_lease_deadline(fixture, seeds.root.sweep()).await?;
    let old_deadline_ms = initial_deadline
        .checked_add(1)
        .ok_or("retained lease deadline overflow")?;
    let retained = retain_first_continuation(
        store,
        &seeds.root,
        initial,
        initial_deadline
            .checked_sub(2)
            .ok_or("retained lease deadline underflow")?,
    )
    .await?;
    assert_eq!(
        postgres_lease_deadline(fixture, seeds.root.sweep()).await?,
        old_deadline_ms
    );
    finish_retained_renewal(store, &seeds.root, retained, old_deadline_ms).await
}

async fn start_retained_renewal(
    store: &impl InventoryStore,
    root: &WorkSpec,
    now_ms: i64,
) -> TestResult<WorkLease> {
    store
        .create_sweep_manifest(root.sweep(), root.scope().account())
        .await?;
    store.seed_works(std::slice::from_ref(root)).await?;
    let initial = store
        .claim(root.sweep(), now_ms, INITIAL_LEASE_MS)
        .await?
        .ok_or("retained-renewal scope was not claimed")?;
    assert_lease(&initial, root, 1, None);
    Ok(initial)
}

async fn retain_first_continuation(
    store: &impl InventoryStore,
    root: &WorkSpec,
    initial: WorkLease,
    observed_at_ms: i64,
) -> TestResult<WorkLease> {
    let (_, retained) = store
        .commit_page_keeping(
            continuation(
                initial,
                observed_at_ms,
                FIRST_TOKEN,
                FIRST_DIGEST,
                None,
                None,
            ),
            1,
        )
        .await?;
    let resolved_retained = retained.ok_or("first continuation did not retain its lease")?;
    assert_lease(&resolved_retained, root, 1, Some(FIRST_TOKEN));
    Ok(resolved_retained)
}

async fn finish_retained_renewal(
    store: &impl InventoryStore,
    root: &WorkSpec,
    retained: WorkLease,
    old_deadline_ms: i64,
) -> TestResult<RenewalResult> {
    store.renew_lease(&retained, RENEWAL_LEASE_MS).await?;
    let (accepted, successor) = store
        .commit_page_keeping(
            continuation(
                retained.clone(),
                old_deadline_ms,
                NEXT,
                SECOND_DIGEST,
                None,
                None,
            ),
            1,
        )
        .await?;
    assert_eq!(accepted.next_generation, Some(1));
    assert!(!accepted.repeated_token);
    let resolved_successor = successor.ok_or("renewed successor did not retain its lease")?;
    assert_lease(&resolved_successor, root, 1, Some(NEXT));

    assert!(matches!(
        store
            .commit_page(continuation(
                retained,
                old_deadline_ms,
                b"stale-retry",
                [9; 32],
                None,
                None,
            ))
            .await,
        Err(StoreError::StaleLease)
    ));
    let completed_at_ms = old_deadline_ms
        .checked_add(1)
        .ok_or("completion timestamp overflow")?;
    store
        .finish_scope(
            resolved_successor,
            ScopeOutcome::Complete,
            completed_at_ms,
            None,
        )
        .await?;
    assert_eq!(
        store.sweep_summary(root.sweep()).await?,
        retained_renewal_summary()
    );
    Ok(RenewalResult { old_deadline_ms })
}

async fn postgres_lease_deadline(fixture: &str, sweep: &SweepId) -> TestResult<i64> {
    let mut connection = PgConnection::connect(fixture).await?;
    let deadline =
        sqlx::query_scalar("SELECT lease_until FROM inventory.work_queue WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(&mut connection)
            .await?;
    connection.close().await?;
    Ok(deadline)
}

async fn assert_retained_renewal_reopened(
    connection: &mut PgConnection,
    seeds: &RenewalSeeds,
    result: RenewalResult,
) -> TestResult {
    let rows = settled_rows(connection, seeds.root.sweep(), 2).await?;
    let [row] = rows.as_slice() else {
        return Err("expected one renewed retained scope after reopen".into());
    };
    assert_settled(
        row,
        &seeds.root,
        (1, 1, Some(NEXT)),
        (
            "complete",
            result
                .old_deadline_ms
                .checked_add(1)
                .ok_or("completion timestamp overflow")?,
            None,
        ),
    )
}

fn retained_renewal_summary() -> SweepSummary {
    SweepSummary {
        complete_scopes: 1,
        ..SweepSummary::default()
    }
}

fn unix_millis() -> TestResult<i64> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(i64::try_from(elapsed.as_millis())?)
}

struct LateSeeds {
    root: WorkSpec,
    child: WorkSpec,
    after_page: [WorkSpec; 2],
    rejected: [WorkSpec; 2],
}

impl LateSeeds {
    fn new(account: &AccountId, sweep: &SweepId) -> TestResult<Self> {
        let root = WorkSpec::new(
            sweep.clone(),
            scope(account, "ListThings0")?,
            None,
            Vec::new(),
        )?;
        let child_scope = scope(account, "ListThings1")?;
        let late_scope = scope(account, "ListThings2")?;
        let bad_scope = late_scope
            .clone()
            .with_context(ContentHash::from_bytes([3; 32]));
        let child = seed(sweep, child_scope.clone(), FIRST_TOKEN, CHILD_BINDINGS)?;
        Ok(Self {
            root,
            child,
            after_page: [
                seed(sweep, late_scope.clone(), FIRST_TOKEN, CHILD_BINDINGS)?,
                seed(sweep, child_scope, RETRY_TOKEN, RETRY_BINDINGS)?,
            ],
            rejected: [
                seed(sweep, late_scope, RETRY_TOKEN, RETRY_BINDINGS)?,
                WorkSpec::new(sweep.clone(), bad_scope, None, Vec::new())?,
            ],
        })
    }

    fn retry(&self) -> &WorkSpec {
        let [retry, _] = &self.rejected;
        retry
    }
}

struct ExcludedSeeds {
    first: WorkSpec,
    retry: WorkSpec,
}

impl ExcludedSeeds {
    fn new(account: &AccountId, sweep: &SweepId) -> TestResult<Self> {
        let root = scope(account, "ListThings0")?;
        let mut first = seed(sweep, root.clone(), FIRST_TOKEN, CHILD_BINDINGS)?;
        first.mark_region_unavailable();
        Ok(Self {
            first,
            retry: seed(sweep, root, RETRY_TOKEN, RETRY_BINDINGS)?,
        })
    }
}

fn seed(sweep: &SweepId, scope: ScopeKey, token: &[u8], bindings: &[u8]) -> TestResult<WorkSpec> {
    Ok(WorkSpec::new(
        sweep.clone(),
        scope,
        Some(token.to_vec()),
        bindings.to_vec(),
    )?)
}

async fn collect_late(store: &impl InventoryStore, seeds: &LateSeeds) -> TestResult<WorkLease> {
    let sweep = seeds.root.sweep();
    let account = seeds.root.scope().account();
    store.create_sweep_manifest(sweep, account).await?;
    store.seed_works(std::slice::from_ref(&seeds.root)).await?;
    let initial = store
        .claim(sweep, 1_000, 5_000)
        .await?
        .ok_or("missing root")?;
    assert_lease(&initial, &seeds.root, 1, None);
    let accepted = store
        .commit_page(continuation(
            initial,
            1_100,
            NEXT,
            FIRST_DIGEST,
            Some(observation(account, "AWS::Example::Kind0", PREFIX_ID)?),
            Some(seeds.child.clone()),
        ))
        .await?;
    assert_eq!(accepted.next_generation, Some(1));
    assert!(!accepted.repeated_token);

    assert!(matches!(
        store.seed_works(&seeds.rejected).await,
        Err(StoreError::WorkContext(WorkContextError::Invalid(
            "work discovery context digest mismatch"
        )))
    ));
    store.seed_works(&seeds.after_page).await?;
    store
        .seed_works(std::slice::from_ref(seeds.retry()))
        .await?;

    let mut claims = store.claim_batch(sweep, 1_200, 5_000, 4).await?;
    let first_late = seeds
        .after_page
        .iter()
        .find(|seed| seed.scope() != seeds.child.scope())
        .ok_or("missing distinct late scope")?;
    assert_eq!(claims.len(), 3);
    let root = take_lease(&mut claims, seeds.root.scope())?;
    let child = take_lease(&mut claims, seeds.child.scope())?;
    let late = take_lease(&mut claims, first_late.scope())?;
    assert!(claims.is_empty());
    assert_lease(&root, &seeds.root, 2, Some(NEXT));
    assert_lease(&child, &seeds.child, 1, Some(FIRST_TOKEN));
    assert_lease(&late, first_late, 1, Some(FIRST_TOKEN));
    let stale_late = late.clone();
    assert_eq!(stale_late.generation(), 1);
    store.release_lease(late).await?;
    let reclaimed = store
        .claim(sweep, 1_300, 5_000)
        .await?
        .ok_or("released late scope was not reclaimed")?;
    assert_lease(&reclaimed, first_late, 3, Some(FIRST_TOKEN));
    assert!(matches!(
        store
            .finish_scope(stale_late.clone(), ScopeOutcome::Partial, 1_350, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    store.commit_page(terminal_page(root, 1_400, None)).await?;
    store
        .finish_scope(child, ScopeOutcome::Complete, 1_500, None)
        .await?;
    store
        .finish_scope(reclaimed, ScopeOutcome::Complete, 1_600, None)
        .await?;
    assert_eq!(store.sweep_summary(sweep).await?, complete_summary());
    Ok(stale_late)
}

async fn collect_excluded(store: &impl InventoryStore, seeds: &ExcludedSeeds) -> TestResult {
    let sweep = seeds.first.sweep();
    store
        .create_sweep_manifest(sweep, seeds.first.scope().account())
        .await?;
    store.seed_works(std::slice::from_ref(&seeds.first)).await?;
    let distinct = seed(
        sweep,
        scope(seeds.first.scope().account(), "ListThings1")?,
        NEXT,
        CHILD_BINDINGS,
    )?;
    assert!(matches!(
        store.seed_works(std::slice::from_ref(&distinct)).await,
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    store.seed_works(std::slice::from_ref(&seeds.retry)).await?;
    assert!(store.claim(sweep, 1_000, 5_000).await?.is_none());
    assert_eq!(store.sweep_summary(sweep).await?, SweepSummary::default());
    Ok(())
}

fn take_lease(leases: &mut Vec<WorkLease>, scope: &ScopeKey) -> TestResult<WorkLease> {
    let index = leases
        .iter()
        .position(|lease| lease.scope() == scope)
        .ok_or("expected scope was not claimed")?;
    Ok(leases.swap_remove(index))
}

fn assert_lease(lease: &WorkLease, seed: &WorkSpec, generation: i64, cursor: Option<&[u8]>) {
    assert_eq!(lease.scope(), seed.scope());
    assert_eq!(lease.generation(), generation);
    assert_eq!(lease.token(), cursor);
    assert_eq!(lease.bindings(), seed.bindings());
}

fn assert_seed_batch(actual: &[WorkSpec], expected: &[WorkSpec]) {
    assert_eq!(actual.len(), expected.len());
    for (current_actual, current_expected) in actual.iter().zip(expected) {
        assert_eq!(current_actual.scope(), current_expected.scope());
        assert_eq!(current_actual.bindings(), current_expected.bindings());
        assert_eq!(
            current_actual.is_region_unavailable(),
            current_expected.is_region_unavailable()
        );
    }
}

async fn assert_late_reopened(
    store: &PgStore,
    connection: &mut PgConnection,
    seeds: &LateSeeds,
    stale_lease: &WorkLease,
) -> TestResult {
    let sweep = seeds.root.sweep();
    let account = seeds.root.scope().account();
    let completed = last_completed_sweep(store, account.as_str())
        .await?
        .ok_or("late-seed sweep was not durably complete")?;
    assert_eq!(
        (completed.sweep_id.as_str(), completed.ended_at_ms),
        (sweep.as_str(), 1_600)
    );
    assert_eq!(store.sweep_summary(sweep).await?, complete_summary());
    assert_eq!(stale_lease.scope(), seeds.after_page[0].scope());
    assert_eq!(stale_lease.generation(), 1);
    assert!(matches!(
        store
            .finish_scope(stale_lease.clone(), ScopeOutcome::Partial, 1_700, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    let resources: Vec<String> =
        sqlx::query_scalar("SELECT id FROM inventory.resources WHERE account=$1 LIMIT 2")
            .bind(account.as_str())
            .fetch_all(&mut *connection)
            .await?;
    assert_eq!(resources, [PREFIX_ID]);

    let [first_late, _] = &seeds.after_page;
    let expected = [
        (&seeds.root, (2, 1, None), 1_400),
        (&seeds.child, (1, 0, Some(FIRST_TOKEN)), 1_500),
        (first_late, (3, 0, Some(FIRST_TOKEN)), 1_600),
    ];
    let rows = settled_rows(connection, sweep, 4).await?;
    assert_eq!(rows.len(), expected.len());
    for row in &rows {
        let scope = decode_scope_key(row.try_get("scope_key")?)?;
        let (seed, lease, at) = expected
            .iter()
            .find(|(seed, _, _)| seed.scope() == &scope)
            .ok_or("unexpected queue or outcome row after late-seed replay")?;
        assert_settled(row, seed, *lease, ("complete", *at, None))?;
    }
    Ok(())
}

async fn assert_excluded_reopened(
    store: &PgStore,
    connection: &mut PgConnection,
    seeds: &ExcludedSeeds,
) -> TestResult {
    let sweep = seeds.first.sweep();
    let completed = last_completed_sweep(store, seeds.first.scope().account().as_str())
        .await?
        .ok_or("excluded-only sweep was not durably complete")?;
    assert_eq!(completed.sweep_id, sweep.as_str());
    assert!(completed.ended_at_ms > 0);
    assert_eq!(store.sweep_summary(sweep).await?, SweepSummary::default());
    assert!(store.claim(sweep, 1_000, 5_000).await?.is_none());

    let rows = settled_rows(connection, sweep, 2).await?;
    let [row] = rows.as_slice() else {
        return Err("expected one excluded scope after the runnable duplicate".into());
    };
    assert_eq!(
        decode_scope_key(row.try_get("scope_key")?)?,
        *seeds.first.scope()
    );
    assert_settled(
        row,
        &seeds.first,
        (0, 0, Some(FIRST_TOKEN)),
        (
            "unobserved",
            completed.ended_at_ms,
            Some(WorkSpec::REGION_UNAVAILABLE_DETAIL),
        ),
    )
}

async fn settled_rows(
    connection: &mut PgConnection,
    sweep: &SweepId,
    limit: i64,
) -> TestResult<Vec<PgRow>> {
    Ok(sqlx::query(
        "SELECT scope_key,state,generation,authority_generation,authority_complete,token,bindings, \
         outcome,observed_at,detail \
         FROM inventory.work_queue FULL JOIN inventory.scope_outcomes USING (sweep_id,scope_key) \
         WHERE sweep_id=$1 LIMIT $2",
    )
    .bind(sweep.as_str())
    .bind(limit)
    .fetch_all(connection)
    .await?)
}

fn assert_settled(
    row: &PgRow,
    seed: &WorkSpec,
    lease: (i64, i64, Option<&[u8]>),
    outcome: (&str, i64, Option<&str>),
) -> TestResult {
    assert_eq!(row.try_get::<i64, _>("state")?, 2);
    assert_eq!(row.try_get::<i64, _>("authority_generation")?, lease.0);
    assert_eq!(row.try_get::<&[u8], _>("bindings")?, seed.bindings());
    assert_eq!(
        (
            row.try_get::<i64, _>("generation")?,
            row.try_get::<i64, _>("authority_complete")?,
            row.try_get::<Option<&[u8]>, _>("token")?,
        ),
        lease
    );
    assert_eq!(
        (
            row.try_get::<&str, _>("outcome")?,
            row.try_get::<i64, _>("observed_at")?,
            row.try_get::<Option<&str>, _>("detail")?,
        ),
        outcome
    );
    Ok(())
}
