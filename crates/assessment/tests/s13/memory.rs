use inventory_core::{
    inventory::{
        AccountId, EdgeSource, Kind, Observation, OperationId, ReferenceTarget, Region, ResourceId,
        ResourceKey, ScopeKey, ServiceId, Tag, TagCoverage, TagObservation, UnresolvedReference,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, InventoryStore, MemorySweep, MemorySweepLimits, MemoryTrace, PageCommit, PgStore,
    PgWriteConfig, ProjectionStore, SchemaRegistry, StageLimits, SweepId, SweepPartition,
    SweepPlan, SweepSelection, SweepSelectionMode, SweepSummary, WorkCommit, WorkLease, WorkSpec,
    decode_scope_key,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, error::Error, num::NonZeroUsize, time::Duration};
use tokio_util::sync::CancellationToken;

#[path = "memory/correspondence.rs"]
mod correspondence;
#[path = "memory/late.rs"]
mod late;
#[path = "memory/retirement.rs"]
mod retirement;
#[path = "memory/settlement.rs"]
mod settlement;

const FIRST_DIGEST: [u8; 32] = [1; 32];
const SECOND_DIGEST: [u8; 32] = [2; 32];
const CHILD_BINDINGS: &[u8] = b"\xa1\x04\x61x";
const CHILD_MEMBER_ID: &str = "target";
const INVENTORY_OBSERVED_AT: i64 = 1_500;
const QUEUE_SCOPES: usize = 4;
const QUEUE_TOKENS: usize = 2;
const QUEUE_BYTES: usize = 1_048_576;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn normal_writer_and_memory_replay_match_after_durable_reopen() -> TestResult {
    let registry = super::postgres_support::reference_registry_for_kinds(2)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-causal-parity".to_owned())?;
    with_parity_databases(async |normal_url, replay_url| {
        compare_normal_and_replay(normal_url, replay_url, registry, &account, &sweep).await
    })
    .await
}

async fn with_parity_databases(check: impl AsyncFnOnce(&str, &str) -> TestResult) -> TestResult {
    let admin_url = inventory_harness::postgres::admin_url()?;
    let first = inventory_harness::postgres::TestDatabase::create(&admin_url).await?;
    let second = match inventory_harness::postgres::TestDatabase::create(&admin_url).await {
        Ok(database) => database,
        Err(error) => {
            first.finish().await?;
            return Err(error.into());
        }
    };
    let result =
        tokio::time::timeout(Duration::from_secs(30), check(first.url(), second.url())).await;
    let first_cleanup = first.finish().await;
    let second_cleanup = second.finish().await;
    result??;
    first_cleanup?;
    second_cleanup?;
    Ok(())
}

async fn compare_normal_and_replay(
    normal_fixture_url: &str,
    replay_fixture_url: &str,
    registry: SchemaRegistry,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    let normal_url = DatabaseUrl::parse(normal_fixture_url)?;
    let replay_url = DatabaseUrl::parse(replay_fixture_url)?;
    let config = PgWriteConfig::new(2)?;
    let normal = PgStore::create_fresh(&normal_url, registry.clone(), config).await?;
    let replay = PgStore::create_fresh(&replay_url, registry.clone(), config).await?;
    let trace = inventory_trace(registry.clone(), account, sweep).await?;
    assert_eq!(
        trace.catalog_digest(),
        registry.digest(),
        "memory replay authority differs from the original registry"
    );
    write_normal_dataset(&normal, account, sweep).await?;
    let normal_stats = normal.sweep_summary(sweep).await?;
    let replay_stats = replay.publish_memory_shadow(trace).await?;
    assert_eq!(replay_stats.resources_inserted, 2);
    assert_eq!(replay_stats.edges_changed, 1);
    assert_eq!(
        normal_stats,
        SweepSummary {
            complete_scopes: 2,
            resources_observed: 2,
            ..SweepSummary::default()
        }
    );
    assert_eq!(normal_stats, replay.sweep_summary(sweep).await?);
    let normal_catalog_pool = sqlx::PgPool::connect(normal_fixture_url).await?;
    let replay_catalog_pool = sqlx::PgPool::connect(replay_fixture_url).await?;
    let normal_catalog: Vec<u8> =
        sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'")
            .fetch_one(&normal_catalog_pool)
            .await?;
    let replay_catalog: Vec<u8> =
        sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'")
            .fetch_one(&replay_catalog_pool)
            .await?;
    assert_original_catalog(&normal_catalog, &registry);
    assert_original_catalog(&replay_catalog, &registry);
    assert_eq!(
        normal_catalog, replay_catalog,
        "normal and replay reviewed catalog bytes differ"
    );
    normal_catalog_pool.close().await;
    replay_catalog_pool.close().await;
    normal.close().await;
    replay.close().await;

    let normal_runtime =
        inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&normal_catalog)?;
    let replay_runtime =
        inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&replay_catalog)?;
    let resolved_normal = PgStore::open(&normal_url, config, &normal_runtime).await?;
    let resolved_replay = PgStore::open(&replay_url, config, &replay_runtime).await?;
    let normal_pool = sqlx::PgPool::connect(normal_fixture_url).await?;
    let replay_pool = sqlx::PgPool::connect(replay_fixture_url).await?;
    assert_durable_inventory_parity(&normal_pool, &replay_pool).await?;
    assert_causal_inventory(&normal_pool, account, sweep).await?;
    assert_causal_inventory(&replay_pool, account, sweep).await?;
    let [normal_revisions, replay_revisions] = [
        assert_projection_changes(&resolved_normal, account, false).await?,
        assert_projection_changes(&resolved_replay, account, false).await?,
    ];
    assert_eq!(
        resolved_normal.sweep_summary(sweep).await?,
        resolved_replay.sweep_summary(sweep).await?
    );
    retirement::assert_after_reopen(
        [
            (&resolved_normal, &normal_pool, normal_revisions),
            (&resolved_replay, &replay_pool, replay_revisions),
        ],
        account,
        sweep,
    )
    .await?;
    resolved_normal.close().await;
    resolved_replay.close().await;
    normal_pool.close().await;
    replay_pool.close().await;
    Ok(())
}

fn assert_original_catalog(catalog: &[u8], registry: &SchemaRegistry) {
    let digest: [u8; 32] = Sha256::digest(catalog).into();
    assert_eq!(
        &digest,
        registry.digest(),
        "stored reviewed catalog differs from the original registry authority"
    );
}

async fn assert_projection_changes(
    store: &PgStore,
    account: &AccountId,
    deleted: bool,
) -> TestResult<[i64; 2]> {
    let mut pending = store.drain_projection(3).await?;
    pending.sort_unstable_by(|left, right| left.key.cmp(&right.key));
    assert_eq!(pending.len(), 2);
    for (change, id) in pending.iter().zip(["source", "target"]) {
        let key = inventory_resource(account, "AWS::Example::Kind0", id)?;
        assert_eq!(change.key.as_ref(), Some(&key));
        assert!(change.revision > 0);
        assert_eq!(change.deleted, deleted);
        assert!(!change.full_rebuild);
    }
    let [source, target] = pending.as_slice() else {
        return Err("expected source and target projection changes".into());
    };
    Ok([source.revision, target.revision])
}

async fn write_normal_dataset(store: &PgStore, account: &AccountId, sweep: &SweepId) -> TestResult {
    let root = inventory_work(account, sweep, None)?;
    let child = inventory_child_work(account, sweep)?;
    let child_scope = child.scope().clone();
    let plan = inventory_plan(store.registry(), account, std::slice::from_ref(&root))?;
    store
        .create_sweep_manifest_with_plan(sweep, account, &plan)
        .await?;
    store.seed_works(&[root.clone()]).await?;
    let initial = store
        .claim(sweep, 1_000, 5_000)
        .await?
        .ok_or("normal writer did not claim its seeded scope")?;
    store
        .commit_page(continuation(
            initial,
            1_100,
            b"root-next",
            FIRST_DIGEST,
            None,
            Some(child),
        ))
        .await?;

    let leases = store.claim_batch(sweep, 1_200, 5_000, 4).await?;
    assert_eq!(leases.len(), 2);
    let child_lease = leases
        .iter()
        .find(|lease| lease.scope() == &child_scope)
        .cloned()
        .ok_or("normal writer did not claim the downstream child")?;
    assert_eq!(child_lease.scope(), &child_scope);
    assert_eq!(child_lease.generation(), 1);
    assert_eq!(child_lease.token(), Some(b"child-start".as_slice()));
    assert_eq!(child_lease.bindings(), CHILD_BINDINGS);
    let root_lease = leases
        .into_iter()
        .find(|lease| lease.scope() == root.scope())
        .ok_or("normal writer did not claim the root continuation")?;
    assert_eq!(root_lease.generation(), 2);
    assert_eq!(root_lease.token(), Some(b"root-next".as_slice()));
    store
        .commit_page(continuation(
            root_lease,
            1_300,
            b"root-next-again",
            SECOND_DIGEST,
            None,
            None,
        ))
        .await?;
    let next_root_lease = store
        .claim(sweep, 1_400, 5_000)
        .await?
        .ok_or("normal writer did not claim the second root continuation")?;
    assert_eq!(next_root_lease.generation(), 3);
    assert_eq!(next_root_lease.token(), Some(b"root-next-again".as_slice()));
    store
        .commit_page(inventory_page(account, next_root_lease)?)
        .await?;
    store
        .commit_page(terminal_page(child_lease, 1_600, None))
        .await?;
    Ok(())
}

async fn inventory_trace(
    registry: SchemaRegistry,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult<MemoryTrace> {
    let limits = MemorySweepLimits {
        queue_scopes: NonZeroUsize::new(2).ok_or("zero queue scope limit")?,
        queue_tokens: NonZeroUsize::new(2).ok_or("zero queue token limit")?,
        queue_bytes: NonZeroUsize::new(QUEUE_BYTES).ok_or("zero queue byte limit")?,
        stage: StageLimits {
            items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
            payload_bytes: NonZeroUsize::new(QUEUE_BYTES).ok_or("zero stage byte limit")?,
        },
        seed_items: NonZeroUsize::new(2).ok_or("zero seed item limit")?,
        seed_bytes: NonZeroUsize::new(QUEUE_BYTES).ok_or("zero seed byte limit")?,
    };
    let memory = MemorySweep::new(account.clone(), registry, limits, CancellationToken::new());
    let root = inventory_work(account, sweep, None)?;
    let plan = inventory_plan(memory.registry(), account, std::slice::from_ref(&root))?;
    memory
        .create_sweep_manifest_with_plan(sweep, account, &plan)
        .await?;
    let child = inventory_child_work(account, sweep)?;
    let child_scope = child.scope().clone();
    memory.seed_works(&[root.clone()]).await?;
    let initial = memory
        .claim(sweep, 1_000, 5_000)
        .await?
        .ok_or("memory replay did not claim its seeded scope")?;
    memory
        .commit_page(continuation(
            initial,
            1_100,
            b"root-next",
            FIRST_DIGEST,
            None,
            Some(child),
        ))
        .await?;

    let leases = memory.claim_batch(sweep, 1_200, 5_000, 4).await?;
    let child_lease = leases
        .iter()
        .find(|lease| lease.scope() == &child_scope)
        .cloned()
        .ok_or("memory replay did not claim the downstream child")?;
    assert_eq!(child_lease.generation(), 1);
    assert_eq!(child_lease.token(), Some(b"child-start".as_slice()));
    assert_eq!(child_lease.bindings(), CHILD_BINDINGS);
    let root_lease = leases
        .into_iter()
        .find(|lease| lease.scope() == root.scope())
        .ok_or("memory replay did not claim the root continuation")?;
    assert_eq!(root_lease.generation(), 2);
    assert_eq!(root_lease.token(), Some(b"root-next".as_slice()));
    memory
        .commit_page(continuation(
            root_lease,
            1_300,
            b"root-next-again",
            SECOND_DIGEST,
            None,
            None,
        ))
        .await?;
    let next_root_lease = memory
        .claim(sweep, 1_400, 5_000)
        .await?
        .ok_or("memory replay did not claim the second root continuation")?;
    assert_eq!(next_root_lease.generation(), 3);
    assert_eq!(next_root_lease.token(), Some(b"root-next-again".as_slice()));
    memory
        .commit_page(inventory_page(account, next_root_lease)?)
        .await?;
    memory
        .commit_page(terminal_page(child_lease, 1_600, None))
        .await?;
    let trace = memory.freeze()?;
    assert_inventory_trace(&trace, account, sweep)?;
    Ok(trace)
}

fn inventory_plan(
    registry: &SchemaRegistry,
    account: &AccountId,
    roots: &[WorkSpec],
) -> TestResult<SweepPlan> {
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    Ok(SweepPlan::new(
        selection,
        *registry.digest(),
        roots.iter().map(WorkSpec::scope),
    )?)
}

fn inventory_child_work(account: &AccountId, sweep: &SweepId) -> TestResult<WorkSpec> {
    let mut child = WorkSpec::new(
        sweep.clone(),
        inventory_scope(account, "ListThings1")?,
        Some(b"child-start".to_vec()),
        CHILD_BINDINGS.to_vec(),
    )?;
    child.mark_scope_member(ResourceId::parse(CHILD_MEMBER_ID)?);
    Ok(child)
}

fn assert_inventory_trace(trace: &MemoryTrace, account: &AccountId, sweep: &SweepId) -> TestResult {
    let [
        WorkCommit::Page(first),
        WorkCommit::Page(second),
        WorkCommit::Page(root_end),
        WorkCommit::Page(child_end),
    ] = trace.work()
    else {
        return Err("expected two root continuations and both terminal pages".into());
    };
    assert_eq!(trace.sweep(), sweep);
    assert_eq!(trace.account(), account);
    assert_eq!(
        [first, second, root_end, child_end].map(|item| (
            item.page.lease.scope().operation().as_str(),
            item.page.lease.generation(),
            item.page.lease.token(),
        )),
        [
            ("ListThings0", 1, None),
            ("ListThings0", 2, Some(b"root-next".as_slice())),
            ("ListThings0", 3, Some(b"root-next-again".as_slice())),
            ("ListThings1", 1, Some(b"child-start".as_slice())),
        ]
    );
    assert_eq!(
        first.page.next_token.as_deref(),
        Some(b"root-next".as_slice())
    );
    assert_eq!(first.page.continuation_digest, Some(FIRST_DIGEST));
    assert_eq!(first.page.children.len(), 1);
    let [child] = first.page.children.as_slice() else {
        return Err("expected one child in the first root page".into());
    };
    let expected_child = inventory_child_work(account, sweep)?;
    assert_eq!(child.scope(), expected_child.scope());
    assert_eq!(child.bindings(), CHILD_BINDINGS);
    assert_eq!(
        second.page.next_token.as_deref(),
        Some(b"root-next-again".as_slice())
    );
    assert_eq!(second.page.continuation_digest, Some(SECOND_DIGEST));
    assert!(second.page.observations.is_empty());
    assert!(second.page.children.is_empty());
    assert!(root_end.page.done);
    assert_eq!(root_end.page.observations.len(), 2);
    assert!(root_end.page.children.is_empty());
    assert!(child_end.page.done);
    assert_eq!(child_end.page.lease.scope(), expected_child.scope());
    assert_eq!(
        child_end.page.lease.token(),
        Some(b"child-start".as_slice())
    );
    assert_eq!(child_end.page.lease.bindings(), CHILD_BINDINGS);
    assert!(child_end.page.observations.is_empty());
    assert_eq!(trace.summary().complete_scopes, 2);
    assert_eq!(trace.summary().resources_observed, 2);
    Ok(())
}

fn inventory_scope(account: &AccountId, operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

fn inventory_work(
    account: &AccountId,
    sweep: &SweepId,
    cursor: Option<&[u8]>,
) -> TestResult<WorkSpec> {
    Ok(WorkSpec::new(
        sweep.clone(),
        inventory_scope(account, "ListThings0")?,
        cursor.map(<[u8]>::to_vec),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(2)?),
            Value::Text(inventory_target_id(account)),
        )])))?
        .into_bytes(),
    )?)
}

fn inventory_page(account: &AccountId, lease: WorkLease) -> TestResult<PageCommit> {
    let source = inventory_resource(account, "AWS::Example::Kind0", "source")?;
    let target_id = inventory_target_id(account);
    let target = inventory_resource(account, "AWS::Example::Kind0", "target")?;
    let source_observation = inventory_observation(source.clone(), "source")?;
    let target_observation = inventory_observation(target.clone(), &target_id)?;
    let reference = UnresolvedReference {
        from: source.clone(),
        relation: inventory_core::inventory::Relation::parse("references")?,
        source: EdgeSource::ReviewedRule,
        target: ReferenceTarget::new(
            target.account.clone(),
            target.region.clone(),
            target.kind.clone(),
            vec![FieldId::new(4)?],
            ResourceId::parse(&target_id)?,
        )?
        .with_candidate_kinds(vec![
            Kind::parse("AWS::Example::Kind0")?,
            Kind::parse("AWS::Example::Kind1")?,
        ])?,
    };
    Ok(PageCommit {
        lease,
        observations: vec![source_observation, target_observation],
        edges: Vec::new(),
        unresolved: vec![reference],
        tags: vec![
            TagObservation::new(
                source,
                TagCoverage::Complete,
                vec![Tag::new("Owner", "s13")?],
            )?,
            TagObservation::new(
                target,
                TagCoverage::Partial,
                vec![Tag::new("Environment", "unverified")?],
            )?,
        ],
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: INVENTORY_OBSERVED_AT,
    })
}

fn inventory_target_id(account: &AccountId) -> String {
    format!(
        "arn:aws:example:us-east-1:{}:thing/target",
        account.as_str()
    )
}

fn inventory_resource(account: &AccountId, kind: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: account.clone(),
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn inventory_observation(key: ResourceKey, name: &str) -> TestResult<Observation> {
    let fields = BTreeMap::from([(Key::Field(FieldId::new(4)?), Value::Text(name.to_owned()))]);
    Ok(Observation::new(
        key,
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?)
}

async fn assert_durable_inventory_parity(
    normal: &sqlx::PgPool,
    replay: &sqlx::PgPool,
) -> TestResult {
    let queries = [
        (
            "resources",
            "SELECT to_jsonb(r)::text FROM inventory.resources r ORDER BY account,region,kind,id",
        ),
        (
            "resource_scopes",
            "SELECT to_jsonb(r)::text FROM inventory.resource_scopes r ORDER BY account,region,kind,id,scope_key",
        ),
        (
            "resource_facets",
            "SELECT to_jsonb(r)::text FROM inventory.resource_facets r ORDER BY account,region,kind,id,service,operation,source_key",
        ),
        (
            "tags",
            "SELECT to_jsonb(r)::text FROM inventory.tags r ORDER BY account,region,kind,id,tag_key",
        ),
        (
            "tag_observations",
            "SELECT to_jsonb(r)::text FROM inventory.tag_observations r ORDER BY account,region,kind,id",
        ),
        (
            "edges",
            "SELECT to_jsonb(r)::text FROM inventory.edges r ORDER BY from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source",
        ),
        (
            "resource_parents",
            "SELECT to_jsonb(r)::text FROM inventory.resource_parents r ORDER BY parent_account,parent_region,parent_kind,parent_id,child_account,child_region,child_kind,child_id,scope_key",
        ),
        (
            "unresolved_refs",
            "SELECT to_jsonb(r)::text FROM inventory.unresolved_refs r ORDER BY from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source",
        ),
        (
            "unresolved_ref_candidates",
            "SELECT to_jsonb(r)::text FROM inventory.unresolved_ref_candidates r ORDER BY from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source,candidate_kind",
        ),
        (
            "reviewed_reference_evidence",
            "SELECT to_jsonb(r)::text FROM inventory.reviewed_reference_evidence r ORDER BY proof,from_account,from_region,from_kind,from_id",
        ),
        (
            "reviewed_reference_grants",
            "SELECT to_jsonb(r)::text FROM inventory.reviewed_reference_grants r ORDER BY proof,target_id",
        ),
        (
            "scope_outcomes",
            "SELECT to_jsonb(r)::text FROM inventory.scope_outcomes r ORDER BY sweep_id,scope_key",
        ),
        (
            "work_queue",
            "SELECT to_jsonb(r)::text FROM inventory.work_queue r ORDER BY sweep_id,scope_key",
        ),
        (
            "work_tokens",
            "SELECT to_jsonb(r)::text FROM inventory.work_tokens r ORDER BY sweep_id,scope_key,digest",
        ),
        (
            "sweeps",
            "SELECT jsonb_build_object('sweep_id',sweep_id,'account',account,'partition',partition,'ended_at',ended_at,'completed',completed)::text FROM inventory.sweeps ORDER BY sweep_id",
        ),
        (
            "scope_members",
            "SELECT to_jsonb(r)::text FROM inventory.scope_members r ORDER BY account,region,scope_key,child_scope,member_id",
        ),
        (
            "projection_outbox",
            "SELECT to_jsonb(r)::text FROM inventory.projection_outbox r ORDER BY resource_key",
        ),
    ];
    for (table, query) in queries {
        let normal_rows: Vec<String> = sqlx::query_scalar(query).fetch_all(normal).await?;
        let replay_rows: Vec<String> = sqlx::query_scalar(query).fetch_all(replay).await?;
        assert_eq!(normal_rows, replay_rows, "durable rows differ in {table}");
    }
    Ok(())
}

async fn assert_causal_inventory(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    assert_resource_rows(pool, account).await?;
    assert_authority_and_edges(pool, account).await?;
    assert_scope_member(pool, account, sweep, Some((0, ""))).await?;
    assert_retirement_and_completion(pool, account, sweep).await
}

async fn assert_scope_member(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
    expected: Option<(i64, &str)>,
) -> TestResult {
    let rows: Vec<(String, String, Vec<u8>, Vec<u8>, String, String, i64, String)> =
        sqlx::query_as(
            "SELECT account,region,scope_key,child_scope,member_id,observed_sweep,missing_complete,completed_sweep FROM inventory.scope_members LIMIT 2",
        )
        .fetch_all(pool)
        .await?;
    let Some(retirement) = expected else {
        assert!(rows.is_empty());
        return Ok(());
    };
    let [(owner, region, root, child, member, observed, misses, completed)] = rows.as_slice()
    else {
        return Err("expected exactly one durable scope member".into());
    };
    assert_eq!(owner.as_str(), account.as_str());
    assert_eq!(region.as_str(), "us-east-1");
    assert_eq!(
        decode_scope_key(root)?,
        inventory_scope(account, "ListThings0")?
    );
    assert_eq!(
        decode_scope_key(child)?,
        inventory_scope(account, "ListThings1")?
    );
    assert_eq!(member.as_str(), CHILD_MEMBER_ID);
    assert_eq!(observed.as_str(), sweep.as_str());
    assert_eq!((*misses, completed.as_str()), retirement);
    Ok(())
}

async fn assert_resource_rows(pool: &sqlx::PgPool, account: &AccountId) -> TestResult {
    let resources: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        resources,
        [
            (
                account.as_str().to_owned(),
                "us-east-1".to_owned(),
                "AWS::Example::Kind0".to_owned(),
                "source".to_owned()
            ),
            (
                account.as_str().to_owned(),
                "us-east-1".to_owned(),
                "AWS::Example::Kind0".to_owned(),
                "target".to_owned()
            ),
        ]
    );
    let tags: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT account,region,kind,id,tag_key,tag_value FROM inventory.tags ORDER BY account,region,kind,id,tag_key",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        tags,
        [(
            account.as_str().to_owned(),
            "us-east-1".to_owned(),
            "AWS::Example::Kind0".to_owned(),
            "source".to_owned(),
            "Owner".to_owned(),
            "s13".to_owned()
        )]
    );
    let coverage: Vec<(String, String)> =
        sqlx::query_as("SELECT id,coverage FROM inventory.tag_observations ORDER BY id")
            .fetch_all(pool)
            .await?;
    assert_eq!(
        coverage,
        [
            ("source".to_owned(), "complete".to_owned()),
            ("target".to_owned(), "partial".to_owned())
        ]
    );
    Ok(())
}

async fn assert_authority_and_edges(pool: &sqlx::PgPool, account: &AccountId) -> TestResult {
    let authorities: Vec<(String, bool, bool)> = sqlx::query_as(
        "SELECT id,source_authority IS NOT NULL,bound_request IS NOT NULL FROM inventory.resource_facets ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        authorities,
        [
            ("source".to_owned(), true, true),
            ("target".to_owned(), true, true)
        ]
    );
    let edges: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM inventory.edges ORDER BY from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        edges,
        [(
            account.as_str().to_owned(),
            "us-east-1".to_owned(),
            "AWS::Example::Kind0".to_owned(),
            "source".to_owned(),
            account.as_str().to_owned(),
            "us-east-1".to_owned(),
            "AWS::Example::Kind0".to_owned(),
            "target".to_owned(),
            "references".to_owned(),
            "reviewed-rule".to_owned(),
        )]
    );
    Ok(())
}

async fn assert_durable_work_history(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    assert_durable_queue(pool, account, sweep).await?;
    assert_continuation_history(pool, account, sweep).await?;
    assert_completed_work(pool, account, sweep).await
}

async fn assert_durable_queue(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    let queues: Vec<(
        Vec<u8>,
        i64,
        i64,
        i64,
        i64,
        Option<Vec<u8>>,
        Vec<u8>,
    )> = sqlx::query_as(
        "SELECT scope_key,state,generation,authority_generation,authority_complete,token,bindings FROM inventory.work_queue WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(queues.len(), 2);
    let root = inventory_work(account, sweep, None)?;
    let child = inventory_child_work(account, sweep)?;
    for (
        scope_bytes,
        state,
        generation,
        authority_generation,
        authority_complete,
        token,
        bindings,
    ) in &queues
    {
        let scope = inventory_engine::inventory::decode_scope_key(scope_bytes)?;
        let lease_state = (
            *state,
            *generation,
            *authority_generation,
            *authority_complete,
            token.as_deref(),
        );
        if scope == *root.scope() {
            assert_eq!(lease_state, (2, 3, 3, 1, None));
            assert_eq!(bindings.as_slice(), root.bindings());
        } else if scope == *child.scope() {
            assert_eq!(lease_state, (2, 1, 1, 0, None));
            assert_eq!(bindings.as_slice(), CHILD_BINDINGS);
        } else {
            return Err("durable queue contains unexpected child work".into());
        }
    }
    Ok(())
}

async fn assert_continuation_history(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    let history: Vec<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT scope_key,digest FROM inventory.work_tokens WHERE sweep_id=$1 ORDER BY digest",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(history.len(), 2);
    let root = inventory_work(account, sweep, None)?;
    for (scope_bytes, digest) in &history {
        assert_eq!(
            inventory_engine::inventory::decode_scope_key(scope_bytes)?,
            *root.scope()
        );
        assert!(
            digest.as_slice() == FIRST_DIGEST.as_slice()
                || digest.as_slice() == SECOND_DIGEST.as_slice()
        );
    }
    assert_eq!(history[0].1.as_slice(), FIRST_DIGEST.as_slice());
    assert_eq!(history[1].1.as_slice(), SECOND_DIGEST.as_slice());
    Ok(())
}

async fn assert_completed_work(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    let outcomes: Vec<(Vec<u8>, String, i64)> = sqlx::query_as(
        "SELECT scope_key,outcome,observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(outcomes.len(), 2);
    let root = inventory_work(account, sweep, None)?;
    let child = inventory_child_work(account, sweep)?;
    let mut root_complete = false;
    let mut child_complete = false;
    for (scope_bytes, outcome, observed_at) in outcomes {
        let scope = inventory_engine::inventory::decode_scope_key(&scope_bytes)?;
        if scope == *root.scope() {
            assert_eq!(
                (outcome.as_str(), observed_at),
                ("complete", INVENTORY_OBSERVED_AT)
            );
            root_complete = true;
        } else if scope == *child.scope() {
            assert_eq!((outcome.as_str(), observed_at), ("complete", 1_600));
            child_complete = true;
        } else {
            return Err("durable outcomes contain unexpected child work".into());
        }
    }
    assert!(root_complete && child_complete);
    Ok(())
}

async fn assert_retirement_and_completion(
    pool: &sqlx::PgPool,
    account: &AccountId,
    sweep: &SweepId,
) -> TestResult {
    retirement::assert_resource_scopes(pool, account, sweep, Some((0, "", INVENTORY_OBSERVED_AT)))
        .await?;
    assert_durable_work_history(pool, account, sweep).await?;
    let completion: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT sweep_id,account,ended_at,completed FROM inventory.sweeps ORDER BY sweep_id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        completion,
        [(
            sweep.as_str().to_owned(),
            account.as_str().to_owned(),
            1_600,
            1
        )]
    );
    Ok(())
}

fn memory(account: &AccountId, registry: SchemaRegistry) -> TestResult<MemorySweep> {
    let work_limit = NonZeroUsize::new(QUEUE_SCOPES).ok_or("zero work limit")?;
    let token_limit = NonZeroUsize::new(QUEUE_TOKENS).ok_or("zero token limit")?;
    let byte_limit = NonZeroUsize::new(QUEUE_BYTES).ok_or("zero byte limit")?;
    Ok(MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes: work_limit,
            queue_tokens: token_limit,
            queue_bytes: byte_limit,
            stage: StageLimits {
                items: NonZeroUsize::new(16).ok_or("zero stage item limit")?,
                payload_bytes: byte_limit,
            },
            seed_items: work_limit,
            seed_bytes: byte_limit,
        },
        CancellationToken::new(),
    ))
}

fn terminal_page(
    lease: WorkLease,
    observed_at_ms: i64,
    observation: Option<Observation>,
) -> PageCommit {
    PageCommit {
        lease,
        observations: observation.into_iter().collect(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms,
    }
}

fn scope(account: &AccountId, operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        account.clone(),
        Region::Global,
        ServiceId::parse("example")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

fn continuation(
    lease: WorkLease,
    observed_at_ms: i64,
    next_token: &[u8],
    digest: [u8; 32],
    observation: Option<Observation>,
    child: Option<WorkSpec>,
) -> PageCommit {
    PageCommit {
        lease,
        observations: observation.into_iter().collect(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: Some(next_token.to_vec()),
        continuation_digest: Some(digest),
        children: child.into_iter().collect(),
        done: false,
        observed_at_ms,
    }
}

fn observation(account: &AccountId, kind: &str, id: &str) -> TestResult<Observation> {
    let key = ResourceKey {
        account: account.clone(),
        region: Region::Global,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    };
    let fields = BTreeMap::from([(Key::Field(FieldId::new(4)?), Value::Text(id.to_owned()))]);
    Ok(Observation::new(
        key,
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?)
}
