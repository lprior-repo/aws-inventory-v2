//! PostgreSQL reference integration tests: same-batch cross-account publication
//! and deterministic group-lock waits. Each test uses a disposable database from
//! `inventory_harness::postgres` and runs only with `INVENTORY_POSTGRES_URL` set.

#[path = "postgres_references/candidates.rs"]
mod candidates;
#[path = "postgres_references/staging.rs"]
mod staging;
#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
#[path = "postgres_references/guard.rs"]
mod guard;
mod postgres_support;

use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, OperationId, ReferenceTarget, Region, Relation,
    ResourceId, ResourceKey, ScopeKey, ServiceId, UnresolvedReference,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, ProjectionStore, SchemaRegistry, SweepId,
    WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, reference_registry};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

const A: &str = "111111111111";
const B: &str = "222222222222";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cross_account_source_and_target_in_one_batch_publish_only_the_final_consistent_graph()
-> TestResult {
    run_with(reference_registry()?, async |store, pool, _| {
        let target_arn = arn(B);
        let mut source = page(
            store,
            "batch-source",
            A,
            vec![observation(A, "source", "source")?],
            &[&target_arn],
            false,
        )
        .await?;
        source.unresolved.push(reference(A, B, "references")?);
        let target = page(
            store,
            "batch-target",
            B,
            vec![observation(B, "target", &target_arn)?],
            &[],
            false,
        )
        .await?;
        let results = store.commit_pages(vec![source, target]).await?;
        assert_eq!(results.len(), 2);
        assert_eq!(endpoints(pool).await?, [(B.into(), "target".into())]);
        let mut published = BTreeSet::new();
        for pending in store.drain_projection(3).await? {
            assert!(!pending.deleted && !pending.full_rebuild);
            published.insert(pending.key.ok_or("publication has no resource key")?);
        }
        assert_eq!(
            published,
            BTreeSet::from([key(A, "source")?, key(B, "target")?])
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn incoming_candidate_committed_during_group_wait_forces_a_fresh_lock_plan() -> TestResult {
    run_with(reference_registry()?, concurrent_insertion).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dependency_reread_uses_read_committed_even_when_new_connections_default_to_repeatable_read()
-> TestResult {
    run_with(reference_registry()?, async |store, pool, url| {
        // quote_ident comes from PostgreSQL, and this unique fixture database
        // is dropped by run_with; no other database or role default is changed.
        let database: String = sqlx::query_scalar("SELECT quote_ident(current_database())")
            .fetch_one(pool)
            .await?;
        let statement = format!(
            "ALTER DATABASE {database} SET default_transaction_isolation='repeatable read'"
        );
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(pool)
            .await?;
        let mut ordinary = PgConnection::connect_with(&pool.connect_options()).await?;
        let default: String = sqlx::query_scalar("SHOW transaction_isolation")
            .fetch_one(&mut ordinary)
            .await?;
        assert_eq!(default, "repeatable read");
        ordinary.close().await?;
        concurrent_insertion(store, pool, url).await
    })
    .await
}

async fn concurrent_insertion(store: &PgStore, pool: &PgPool, url: &str) -> TestResult {
    collect_target(store, "reread-initial-b", B, "not-the-target").await?;
    let value = arn(B);
    let mut source = page(
        store,
        "reread-new-a",
        A,
        vec![observation(A, "source", "source-name")?],
        &[&value],
        false,
    )
    .await?;
    source.unresolved.push(reference(A, B, "references")?);
    let target = page(
        store,
        "reread-change-b",
        B,
        vec![observation(B, "target", &value)?],
        &[],
        false,
    )
    .await?;
    let peer = crate::postgres_references::catalog_store::open_store(url, PgWriteConfig::default())
        .await?;
    let mut outbox = pool.begin().await?;
    let publication_pid = pid(&mut outbox).await?;
    sqlx::query("SELECT pg_advisory_xact_lock(14,1)")
        .execute(&mut *outbox)
        .await?;
    let driver = async {
        let source_pid = match wait_blocked(pool, publication_pid, 1).await {
            Ok(waiters) => *waiters.first().ok_or("source writer not waiting")?,
            Err(error) => {
                outbox.rollback().await?;
                return Err(error);
            }
        };
        // Queue a source-group blocker BEFORE allowing the source commit. Its
        // lock is granted when A commits; B then must discover A in a fresh
        // snapshot, roll back its initial B-only plan, and wait for this lock.
        let mut source_group = pool.begin().await?;
        let source_group_pid = pid(&mut source_group).await?;
        let source_guard = async {
            lock_group(&mut source_group, A).await?;
            let witnessed = wait_blocked(pool, source_group_pid, 1).await;
            source_group.rollback().await?;
            witnessed.map(|_| ())
        };
        let publish = async {
            let waiting = wait_blocked(pool, source_pid, 2).await;
            outbox.rollback().await?;
            waiting.map(|_| ())
        };
        let (guarded, target, published) =
            tokio::join!(source_guard, peer.commit_page(target), publish);
        guarded?;
        target?;
        published?;
        Ok(())
    };
    let (source, driver) = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::join!(store.commit_page(source), driver)
    })
    .await?;
    peer.close().await;
    source?;
    driver?;
    assert_eq!(
        endpoints(pool).await?,
        [(B.to_owned(), "target".to_owned())]
    );
    let seen: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.resource_scopes WHERE account=$1 AND id='target'",
    )
    .bind(B)
    .fetch_one(pool)
    .await?;
    assert_eq!(seen, 1, "retry must not duplicate scope ownership");
    Ok(())
}

async fn run_with(
    registry: SchemaRegistry,
    check: impl AsyncFn(&PgStore, &PgPool, &str) -> TestResult,
) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = check(&store, &pool, database.url()).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

fn key(account: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse(id)?,
    })
}

fn observation(account: &str, id: &str, value: &str) -> TestResult<Observation> {
    let fields = BTreeMap::from([(Key::Field(FieldId::new(4)?), Value::Text(value.to_owned()))]);
    Ok(Observation::new(
        key(account, id)?,
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?)
}

fn work(sweep: &str, account: &str, references: &[&str]) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    // Relation source paths in the fixture read request fields 2 and 3.
    let fields = references
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let field = u32::try_from(index)?
                .checked_add(2)
                .ok_or("field overflow")?;
            Ok((
                Key::Field(FieldId::new(field)?),
                Value::Text((*value).to_owned()),
            ))
        })
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    Ok(WorkSpec::new(
        SweepId::new(sweep.to_owned())?,
        scope,
        None,
        Record::encode(&Value::Map(fields))?.into_bytes(),
    )?)
}

async fn page(
    store: &PgStore,
    sweep: &str,
    account: &str,
    observations: Vec<Observation>,
    references: &[&str],
    done: bool,
) -> TestResult<PageCommit> {
    store
        .create_sweep_manifest(&SweepId::new(sweep.to_owned())?, account)
        .await?;
    store
        .seed_works(&[work(sweep, account, references)?])
        .await?;
    let lease = store
        .claim(&SweepId::new(sweep.to_owned())?, 100, 10_000)
        .await?
        .ok_or("missing lease")?;
    Ok(PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: (!done).then(|| b"next-page".to_vec()),
        continuation_digest: (!done).then(|| Sha256::digest(b"next-page").into()),
        children: Vec::new(),
        done,
        observed_at_ms: 101,
    })
}

async fn collect_target(store: &PgStore, sweep: &str, account: &str, value: &str) -> TestResult {
    let page = page(
        store,
        sweep,
        account,
        vec![observation(account, "target", value)?],
        &[],
        true,
    )
    .await?;
    store.commit_page(page).await?;
    Ok(())
}

async fn pid(tx: &mut Transaction<'_, Postgres>) -> TestResult<i32> {
    Ok(sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await?)
}

async fn lock_group(tx: &mut Transaction<'_, Postgres>, account: &str) -> TestResult {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended(ROW($1::text,'us-east-1'::text,'AWS::Example::Kind0'::text)::text,14))",
    )
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn wait_blocked(pool: &PgPool, blocker: i32, minimum: usize) -> TestResult<Vec<i32>> {
    for _ in 0..500 {
        let rows: Vec<i32> = sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity WHERE pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid)) ORDER BY pid",
        )
        .bind(blocker)
        .fetch_all(pool)
        .await?;
        if rows.len() >= minimum {
            return Ok(rows);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Err(format!("expected {minimum} sessions waiting on backend {blocker}").into())
}

fn arn(account: &str) -> String {
    format!("arn:aws:example:us-east-1:{account}:thing/target")
}

fn reference(account: &str, target: &str, relation: &str) -> TestResult<UnresolvedReference> {
    let from = key(account, "source")?;
    Ok(UnresolvedReference {
        target: ReferenceTarget::new(
            AccountId::parse(target)?,
            from.region.clone(),
            from.kind.clone(),
            vec![FieldId::new(4)?],
            ResourceId::parse(&arn(target))?,
        )?,
        from,
        relation: Relation::parse(relation)?,
        source: EdgeSource::ReviewedRule,
    })
}

async fn endpoints(pool: &PgPool) -> TestResult<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT to_account,to_id FROM inventory.edges WHERE from_account=$1 AND from_id='source' ORDER BY to_account,to_id",
    )
    .bind(A)
    .fetch_all(pool)
    .await?)
}
