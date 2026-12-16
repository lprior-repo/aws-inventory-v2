use super::*;
use crate::execution::test_transport::{Resources, TestResult};
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{SchemaRegistry, WorkLease};
use sqlx::Executor;
use std::time::Instant;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn offline_seed_batch_ab_drains_more_than_two_thousand_roots() -> TestResult<()> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let regions = [Region::parse("us-east-1")?, Region::parse("us-west-2")?];
    let mut observed = None;
    for pair in 0..10 {
        let first_candidate = pair % 2 == 0;
        for candidate in [first_candidate, !first_candidate] {
            let sample =
                seed_drain_arm(&catalog, &resources, &progress, &regions, candidate).await?;
            if let Some((expected, expected_counts)) = &observed {
                if expected != &sample.coverage || expected_counts != &sample.counts {
                    return Err("sequential and batched terminal coverage differs".into());
                }
            } else {
                observed = Some((sample.coverage.clone(), sample.counts));
            }
            println!(
                "seed_drain_ab candidate={} roots={} pending={} terminal={} durable_us={}",
                candidate, sample.counts.0, sample.counts.1, sample.counts.2, sample.elapsed_us,
            );
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancellation_during_later_seed_batch_preserves_partial_commit_and_drains_claims()
-> TestResult<()> {
    const BATCH_SIZE: usize = 1_000;
    const LOCK_KEY: i64 = 5_107_836_905_334_131_204;
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let pool = crate::test_store::reader(&database).await?;
    let context = resources.runtime(&catalog, &store, &progress)?;
    let sweep = SweepId::new(format!("cancel-seed-{}", uuid::Uuid::new_v4()))?;
    let regions = [Region::parse("us-east-1")?, Region::parse("us-west-2")?];
    let (work, _) = enumeration_work(&context, &sweep, &regions)?;
    let work = work
        .get(..=BATCH_SIZE)
        .ok_or("expected at least one root in the second batch")?;
    pool.execute("CREATE SEQUENCE seed_batch_interlock_counter START 1")
        .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION seed_batch_interlock() RETURNS trigger LANGUAGE plpgsql AS $$\
         BEGIN IF nextval('seed_batch_interlock_counter') = {next} THEN \
         PERFORM pg_advisory_xact_lock({LOCK_KEY}); END IF; RETURN NEW; END; $$",
        next = BATCH_SIZE + 1,
    )))
    .execute(&pool)
    .await?;
    pool.execute(
        "CREATE TRIGGER seed_batch_interlock_trigger BEFORE INSERT ON work_queue \
         FOR EACH ROW EXECUTE FUNCTION seed_batch_interlock()",
    )
    .await?;
    let mut lock_connection = pool.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *lock_connection)
        .await?;

    {
        let producer = ProducerBarrier::new();
        let executor = context.bootstrap.executor;
        let (finished, stopped) = tokio::sync::oneshot::channel();
        let seed = async {
            let result = persist_seed_batches(&context, work, &producer).await;
            producer.finish();
            let _ = finished.send(());
            result
        };
        let drain = drain_catalog_roots(&store, &sweep, executor, Some(&producer));
        let run = async { tokio::join!(seed, drain) };
        tokio::pin!(run);
        let mut probe = tokio::time::interval(std::time::Duration::from_millis(10));
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            tokio::select! {
                biased;
                result = &mut run => {
                    return Err(format!("seed and drain ended before second-batch interlock: {result:?}").into());
                }
                _ = probe.tick() => {
                    if advisory_lock_waiting(&mut lock_connection, LOCK_KEY).await? {
                        return TestResult::Ok(());
                    }
                }
            }
        }
    })
    .await??;
        let committed_before_cancel: i64 =
            sqlx::query_scalar("SELECT count(*) FROM work_queue WHERE sweep_id=$1")
                .bind(sweep.as_str())
                .fetch_one(&mut *lock_connection)
                .await?;
        if committed_before_cancel != i64::try_from(BATCH_SIZE)? {
            return Err("later seed batch blocked before one full batch committed".into());
        }

        executor.cancel();
        let cancelled = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::select! {
                result = &mut run => Some(result),
                _ = stopped => None,
            }
        })
        .await?;
        sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(LOCK_KEY)
            .execute(&mut *lock_connection)
            .await?;
        drop(lock_connection);
        let (seeded, drained) = match cancelled {
            Some(result) => result,
            None => tokio::time::timeout(std::time::Duration::from_secs(30), &mut run).await?,
        };
        if !matches!(&seeded, Err(error) if error.is_cancelled())
            || matches!(&drained, Err(error) if !error.is_cancelled())
        {
            return Err(
                "cancellation during second batch did not cancel the seed and drain".into(),
            );
        }
    }
    drop(context);
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE state=0), count(*) FILTER (WHERE state=1), \
         count(*) FILTER (WHERE state=2) FROM work_queue WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&pool)
    .await?;
    if counts.0 != i64::try_from(BATCH_SIZE)?
        || counts.2 != 0
        || counts.1.checked_add(counts.3) != Some(counts.0)
    {
        return Err(
            format!("cancellation published later roots or stranded claims: {counts:?}").into(),
        );
    }
    pool.execute("DROP TRIGGER seed_batch_interlock_trigger ON work_queue")
        .await?;
    let resumed = Resources::new("us-east-1").await?;
    let retry = resumed.runtime(&catalog, &store, &progress)?;
    store
        .seed_works(work)
        .await
        .map_err(|error| format!("retry seed: {error}"))?;
    drain_catalog_roots(&store, &sweep, retry.bootstrap.executor, None)
        .await
        .map_err(|error| format!("retry drain: {error}"))?;
    let completed: (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE state=2) FROM work_queue WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&pool)
    .await?;
    let expected = i64::try_from(work.len())?;
    if completed != (expected, expected) {
        return Err(
            format!("retry failed to reach complete terminal coverage: {completed:?}").into(),
        );
    }
    drop(retry);
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

async fn advisory_lock_waiting(
    connection: &mut sqlx::PgConnection,
    key: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted \
         AND classid=($1::bigint >> 32)::oid AND objid=($1::bigint & 4294967295)::oid AND objsubid=1 \
         AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))",
    )
    .bind(key)
    .fetch_one(connection)
    .await
}

struct ArmSample {
    coverage: Vec<Vec<u8>>,
    counts: (i64, i64, i64),
    elapsed_us: u128,
}

async fn seed_drain_arm(
    catalog: &RuntimeCatalog<'_>,
    resources: &Resources,
    progress: &crate::control::Progress,
    regions: &[Region],
    candidate: bool,
) -> TestResult<ArmSample> {
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let pool = crate::test_store::reader(&database).await?;
    let context = resources.runtime(catalog, &store, progress)?;
    let sweep = SweepId::new(format!("seed-drain-{}", uuid::Uuid::new_v4()))?;
    let started = Instant::now();
    let (work, _) = enumeration_work(&context, &sweep, regions)?;
    if work.len() <= 2_000 {
        return Err(format!("expected >2000 catalog roots, found {}", work.len()).into());
    }
    if candidate {
        let producer = ProducerBarrier::new();
        let seed = async {
            let result = persist_seed_batches(&context, &work, &producer).await;
            producer.finish();
            result
        };
        let drain =
            drain_catalog_roots(&store, &sweep, context.bootstrap.executor, Some(&producer));
        let (seeded, drained) = tokio::join!(seed, drain);
        seeded?;
        drained?;
    } else {
        store.seed_works(&work).await?;
        drain_catalog_roots(&store, &sweep, context.bootstrap.executor, None).await?;
    }
    let elapsed_us = started.elapsed().as_micros();
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE state=0), count(*) FILTER (WHERE state=2) \
         FROM work_queue WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&pool)
    .await?;
    if counts.0 != i64::try_from(work.len())? || counts.1 != 0 || counts.2 != counts.0 {
        return Err("root queue did not reach a fully terminal durable state".into());
    }
    let coverage =
        sqlx::query_scalar("SELECT scope_key FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key")
            .bind(sweep.as_str())
            .fetch_all(&pool)
            .await?;
    drop(context);
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(ArmSample {
        coverage,
        counts,
        elapsed_us,
    })
}

async fn drain_catalog_roots<S: InventoryStore>(
    store: &S,
    sweep: &SweepId,
    executor: &inventory_engine::limiter::ApiExecutor,
    producer: Option<&ProducerBarrier>,
) -> Result<SweepSummary, SweepError> {
    let claim = |limit| async move {
        store
            .claim_batch(sweep, now_ms()?, 60_000, limit)
            .await
            .map_err(SweepError::from)
    };
    let process = |lease: WorkLease| async move {
        store
            .finish_scope(lease, ScopeOutcome::Complete, now_ms()?, None)
            .await
            .map_err(SweepError::from)?;
        Ok(SweepSummary::default())
    };
    match producer {
        Some(producer) => {
            scheduler::run_with_producer(
                64,
                || !executor.is_cancelled(),
                || 0,
                tokio::time::Instant::now,
                claim,
                process,
                |_| {},
                producer,
                executor,
            )
            .await
        }
        None => {
            scheduler::run(
                64,
                || !executor.is_cancelled(),
                || 0,
                tokio::time::Instant::now,
                claim,
                process,
                |_| {},
            )
            .await
        }
    }
}
