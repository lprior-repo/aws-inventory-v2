#[path = "commit_concurrency/batch_leases.rs"]
mod batch_leases;
#[path = "commit_concurrency/batches.rs"]
mod batches;
#[path = "commit_concurrency/cardinality.rs"]
mod cardinality;
#[path = "commit_concurrency/empty_bulk.rs"]
mod empty_bulk;
#[path = "commit_concurrency/finishes.rs"]
mod finishes;
#[path = "commit_concurrency/progress.rs"]
mod progress;
#[path = "commit_concurrency/recovery.rs"]
mod recovery;
#[path = "commit_concurrency/references.rs"]
mod references;
#[path = "commit_concurrency/reread.rs"]
mod reread;
#[path = "commit_concurrency/terminal.rs"]
mod terminal;

use super::{
    DatabaseUrl, PgPool, PgStore, PgWriteConfig, TestResult, claim, run, run_with, support,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EdgeSource, Observation, ReferenceTarget, Relation, ResourceId, ScopeKey,
    UnresolvedReference,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{PageCommit, SchemaRegistry, SweepId, WorkSpec};
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;
use std::time::Duration;

const A: &str = "111111111111";
const B: &str = "222222222222";
const C: &str = "333333333333";
const D: &str = "444444444444";

fn key(account: &str, id: &str) -> TestResult<inventory_core::inventory::ResourceKey> {
    let mut key = support::resource(id)?;
    key.account = AccountId::parse(account)?;
    Ok(key)
}

fn observation(account: &str, id: &str, value: &str) -> TestResult<Observation> {
    Ok(Observation::new(
        key(account, id)?,
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(1)?),
            Value::Text(value.to_owned()),
        )])))?,
        &Exclusions::none(),
        None,
    )?)
}

fn work(sweep: &str, account: &str, references: &[&str]) -> TestResult<WorkSpec> {
    let template = support::scope("us-east-1")?;
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        template.region().clone(),
        template.service().clone(),
        template.operation().clone(),
        None,
    )?;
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
    Ok(support::page(
        claim(store, sweep, 100).await?,
        observations,
        done,
        (!done).then(|| b"next-page".to_vec()),
        101,
    ))
}

async fn simple(store: &PgStore, sweep: &str, account: &str) -> TestResult<PageCommit> {
    page(
        store,
        sweep,
        account,
        vec![observation(account, "item", "value")?],
        &[],
        false,
    )
    .await
}

async fn pid(tx: &mut Transaction<'_, Postgres>) -> TestResult<i32> {
    Ok(sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await?)
}

async fn lock_group(tx: &mut Transaction<'_, Postgres>, account: &str) -> TestResult {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended(ROW($1::text,'us-east-1'::text,'AWS::Example::Thing'::text)::text,14))")
        .bind(account).execute(&mut **tx).await?;
    Ok(())
}

async fn wait_blocked(pool: &PgPool, blocker: i32, minimum: usize) -> TestResult<Vec<i32>> {
    for _ in 0..500 {
        let rows: Vec<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid)) ORDER BY pid")
            .bind(blocker).fetch_all(pool).await?;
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

fn cross_registry() -> TestResult<SchemaRegistry> {
    reference_registry(false)
}

fn reference_registry(selected: bool) -> TestResult<SchemaRegistry> {
    let owner = support::wire_map([
        (1, Value::Int(1)),
        (2, Value::Text("aws".into())),
        (3, Value::Text("example".into())),
        (4, Value::Text("thing/".into())),
        (5, Value::Int(0)),
    ])?;
    let relations = [(2, "references"), (3, "depends-on")]
        .into_iter()
        .map(|(source, relation)| {
            support::wire_map([
                (1, Value::Text("AWS::Example::Thing".into())),
                (
                    2,
                    Value::List(vec![Value::Int(if selected { 1 } else { source })]),
                ),
                (3, Value::Text("AWS::Example::Thing".into())),
                (4, Value::List(vec![Value::Int(1)])),
                (5, Value::Text(relation.into())),
                (6, Value::Int(0)),
                (7, Value::Int(1)),
                (8, owner.clone()),
                (10, Value::Int(i64::from(!selected))),
            ])
        })
        .collect::<TestResult<Vec<_>>>()?;
    let bytes = support::typed_relationship_catalog(relations, false)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    Ok(SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?)
}

fn reference(account: &str, target: &str, relation: &str) -> TestResult<UnresolvedReference> {
    let from = key(account, "source")?;
    Ok(UnresolvedReference {
        target: ReferenceTarget::new(
            AccountId::parse(target)?,
            from.region.clone(),
            from.kind.clone(),
            vec![FieldId::new(1)?],
            ResourceId::parse(&arn(target))?,
        )?,
        from,
        relation: Relation::parse(relation)?,
        source: EdgeSource::ReviewedRule,
    })
}

async fn endpoints(pool: &PgPool) -> TestResult<Vec<(String, String)>> {
    Ok(sqlx::query_as("SELECT to_account,to_id FROM inventory.edges WHERE from_account=$1 AND from_id='source' ORDER BY to_account,to_id")
        .bind(A).fetch_all(pool).await?)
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
