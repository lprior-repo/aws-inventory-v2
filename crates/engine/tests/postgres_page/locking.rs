use super::{TestResult, pages};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{PageCommit, PgStore, SweepId, WorkSpec};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn independent_writers_reach_the_write_phase_concurrently() -> TestResult {
    pages::run(async |store, pool, _| {
        install_write_barrier(pool).await?;
        for writers in [2, 8] {
            independent_schedule(store, pool, writers).await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn conflicting_writers_serialize_before_the_write_phase() -> TestResult {
    pages::run(async |store, pool, _| {
        let writes = prepare_writes(store, 2, false, "same-group").await?;
        install_write_barrier(pool).await?;
        let mut blocker = pool.begin().await?;
        hold_write_barrier(&mut blocker).await?;

        let commits = writes.into_iter().map(|page| store.commit_page(page));
        let (results, release) = tokio::join!(
            async { futures_util::future::join_all(commits).await },
            async { release_after_wait(blocker, pool, 2, 1).await }
        );
        release?;
        for result in results {
            result?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_a_blocked_write_rolls_back_and_releases_its_domain_locks() -> TestResult {
    pages::run(async |store, pool, _| {
        install_write_barrier(pool).await?;
        let mut writes = prepare_writes(store, 1, false, "cancelled-write").await?;
        let page = writes.pop().ok_or("prepared page is missing")?;
        let lease = page.lease.clone();
        let mut blocker = pool.begin().await?;
        hold_write_barrier(&mut blocker).await?;

        let cancelled = {
            let commit = store.commit_page(page);
            tokio::pin!(commit);
            let waiting = wait_for_lock_waiters(pool, 1, 1);
            tokio::pin!(waiting);
            tokio::select! {
                result = &mut commit => {
                    result?;
                    return Err("writer unexpectedly passed the held barrier".into());
                }
                ready = &mut waiting => {
                    ready?;
                    Ok::<bool, Box<dyn std::error::Error>>(
                        tokio::time::timeout(Duration::from_millis(50), &mut commit)
                            .await
                            .is_err(),
                    )
                }
            }
        }?;
        blocker.rollback().await?;
        if !cancelled {
            return Err("blocked commit completed before cancellation".into());
        }
        let rows: i64 =
            sqlx::query_scalar("SELECT count(*) FROM inventory.resources WHERE id='resource-0'")
                .fetch_one(pool)
                .await?;
        if rows != 0 {
            return Err("cancelled commit persisted rows".into());
        }
        store
            .commit_page(pages::page(
                lease,
                vec![observation("123456789012", "after-cancel")?],
                2,
                3,
            ))
            .await?;
        let next_rows: i64 =
            sqlx::query_scalar("SELECT count(*) FROM inventory.resources WHERE id='after-cancel'")
                .fetch_one(pool)
                .await?;
        if next_rows != 1 {
            return Err("retry did not write exactly one row".into());
        }
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with pg_stat_statements"]
async fn nonempty_domains_keep_two_read_committed_discovery_reads() -> TestResult {
    pages::run(async |store, pool, _| {
        sqlx::query("CREATE EXTENSION pg_stat_statements")
            .execute(pool)
            .await?;
        let lease = pages::seed(store, "nonempty-domain").await?;
        let page = pages::page(
            lease,
            vec![observation("123456789012", "discovery-control")?],
            1,
            2,
        );
        let before = discovery_calls(pool).await?;
        store.commit_page(page).await?;
        let after = discovery_calls(pool).await?;
        if after.checked_sub(before) != Some(2) {
            return Err(
                format!("expected two discovery reads, counters {before} to {after}").into(),
            );
        }
        Ok(())
    })
    .await
}

async fn discovery_calls(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements \
         WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) \
         AND query LIKE 'WITH base AS MATERIALIZED%'",
    )
    .fetch_one(pool)
    .await?)
}

async fn independent_schedule(store: &PgStore, pool: &PgPool, writers: usize) -> TestResult {
    let pages = prepare_writes(store, writers, true, &format!("independent-{writers}")).await?;
    let mut blocker = pool.begin().await?;
    hold_write_barrier(&mut blocker).await?;

    let commits = pages.into_iter().map(|page| store.commit_page(page));
    let (results, release) = tokio::join!(
        async { futures_util::future::join_all(commits).await },
        async { release_after_wait(blocker, pool, writers, writers).await }
    );
    release?;
    for result in results {
        result?;
    }
    Ok(())
}

async fn release_after_wait(
    blocker: sqlx::Transaction<'_, sqlx::Postgres>,
    pool: &PgPool,
    total: usize,
    inserts: usize,
) -> TestResult {
    let ready = wait_for_lock_waiters(pool, total, inserts).await;
    if ready.is_ok() {
        blocker.commit().await?;
    } else {
        blocker.rollback().await?;
    }
    ready
}

async fn prepare_writes(
    store: &PgStore,
    writers: usize,
    independent: bool,
    sweep: &str,
) -> TestResult<Vec<PageCommit>> {
    if !independent {
        let parents = [
            observation("123456789012", "parent-0")?,
            observation("123456789012", "parent-1")?,
        ];
        let lease = pages::seed(store, &format!("{sweep}-parents")).await?;
        store
            .commit_page(pages::terminal_page(lease, parents.into(), 1))
            .await?;
    }
    let mut writes = Vec::with_capacity(writers);
    for index in 0..writers {
        let sweep_id = SweepId::new(if independent {
            format!("{sweep}-{index}")
        } else {
            sweep.to_owned()
        })?;
        let account = if independent {
            format!(
                "{:012}",
                index
                    .checked_add(if writers == 2 { 21 } else { 81 })
                    .ok_or("account overflow")?
            )
        } else {
            "123456789012".to_owned()
        };
        let parent = (!independent).then(|| format!("parent-{index}"));
        store
            .seed_works(&[work(sweep_id.as_str(), &account, parent.as_deref())?])
            .await?;
        let lease = store
            .claim(&sweep_id, 1, 10_000)
            .await?
            .ok_or("seeded scope did not yield a lease")?;
        let observation = observation(&account, &format!("resource-{index}"))?;
        writes.push(pages::page(lease, vec![observation], 1, 2));
    }
    Ok(writes)
}

fn work(sweep: &str, account: &str, parent: Option<&str>) -> TestResult<WorkSpec> {
    let inner_parent = parent
        .map(|id| -> TestResult<ResourceKey> {
            Ok(ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::Example::Kind0")?,
                id: ResourceId::parse(id)?,
            })
        })
        .transpose()?;
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        inventory_core::inventory::Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        inner_parent,
    )?;
    Ok(WorkSpec::new(
        inventory_engine::inventory::SweepId::new(sweep.to_owned())?,
        scope,
        None,
        Vec::new(),
    )?)
}

fn observation(account: &str, id: &str) -> TestResult<Observation> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Kind0")?,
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

async fn install_write_barrier(pool: &PgPool) -> TestResult {
    sqlx::query("CREATE FUNCTION inventory.test_pause_resource_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(935172,432291); RETURN NEW; END $$")
        .execute(pool)
        .await?;
    sqlx::query("CREATE TRIGGER test_pause_resource_write BEFORE INSERT ON inventory.resources FOR EACH ROW EXECUTE FUNCTION inventory.test_pause_resource_write()")
        .execute(pool)
        .await?;
    Ok(())
}

async fn hold_write_barrier(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> TestResult {
    sqlx::query("SELECT pg_advisory_xact_lock(935172,432291)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn wait_for_lock_waiters(
    pool: &PgPool,
    total: usize,
    inserts: usize,
) -> TestResult {
    for _ in 0..500 {
        let counts: (i64, i64) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE wait_event_type='Lock' AND wait_event='advisory'), \
                    count(*) FILTER (WHERE wait_event_type='Lock' AND wait_event='advisory' AND query ILIKE '%INSERT INTO resources%') \
             FROM pg_stat_activity WHERE pid<>pg_backend_pid() AND datname=current_database()",
        )
        .fetch_one(pool)
        .await?;
        if counts == (i64::try_from(total)?, i64::try_from(inserts)?) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Err(format!("writer barrier did not reach ({total} lock waiters, {inserts} inserts)").into())
}
