//! Bounded, synthetic PostgreSQL diagnostics. SQL statement counts exclude
//! transaction control. They are not network packet counts. WAL is server-side
//! statement attribution, and the timer covers the entire durable API call.
use super::{TestResult, pages};
use inventory_core::inventory::{Tag, TagCoverage, TagObservation};
use inventory_core::record::{Exclusions, Value};
use inventory_engine::inventory::{PgStore, SweepId};
use sqlx::PgPool;
use std::time::Instant;

type Counters = (i64, i64, i64, f64, i64, i64);

async fn counters(pool: &PgPool) -> TestResult<Counters> {
    Ok(sqlx::query_as(
        "SELECT coalesce(sum(calls) FILTER (WHERE query NOT IN ('BEGIN','BEGIN ISOLATION LEVEL READ COMMITTED','COMMIT','ROLLBACK')),0)::bigint,
        coalesce(sum(wal_bytes),0)::bigint,
        coalesce(sum(calls) FILTER (WHERE query LIKE 'WITH base AS MATERIALIZED%'),0)::bigint,
        coalesce(sum(total_exec_time) FILTER (WHERE query LIKE 'WITH base AS MATERIALIZED%'),0)::float8,
        coalesce(sum(calls) FILTER (WHERE query='ROLLBACK'),0)::bigint,
        coalesce(sum(calls) FILTER (WHERE query='COMMIT'),0)::bigint
        FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database())
        AND query NOT LIKE '%pg_stat_statements%'",
    ).fetch_one(pool).await?)
}

fn delta(after: i64, before: i64) -> TestResult<i64> {
    after
        .checked_sub(before)
        .ok_or_else(|| "counter overflow".into())
}

async fn report(pool: &PgPool, before: Counters, start: Instant, label: &str) -> TestResult {
    let duration_us = start.elapsed().as_micros();
    let after = counters(pool).await?;
    super::verify(delta(after.5, before.5)?, 1)?;
    println!(
        "WRITES {label} duration_us={duration_us} statements={} wal_bytes={} discovery_calls={} discovery_ms={:.4} rollbacks={}",
        delta(after.0, before.0)?,
        delta(after.1, before.1)?,
        delta(after.2, before.2)?,
        after.3 - before.3,
        delta(after.4, before.4)?
    );
    Ok(())
}

#[tokio::test]
#[ignore = "controlled PostgreSQL probe, requires pg_stat_statements"]
async fn grouped_barrier_and_cursor_probe() -> TestResult {
    for count in [1, 8, 32] {
        pages::run(async |store, pool, _| {
            sqlx::query("CREATE EXTENSION pg_stat_statements")
                .execute(pool)
                .await?;
            let parent = pages::seed(store, "parents").await?;
            let rows = (0..count)
                .map(|i| pages::observation(&format!("p-{i}"), [], Exclusions::none()))
                .collect::<TestResult<Vec<_>>>()?;
            store
                .commit_page(pages::terminal_page(parent, rows, 2))
                .await?;
            let works = (0..count)
                .map(|i| pages::work("children", Some(pages::key(&format!("p-{i}"))?)))
                .collect::<TestResult<Vec<_>>>()?;
            store.seed_works(&works).await?;
            for token in 1..=5 {
                write_run(store, pool, count, token).await?;
            }
            Ok(())
        })
        .await?;
    }
    Ok(())
}

async fn write_run(store: &PgStore, pool: &PgPool, count: u16, token: u8) -> TestResult {
    let leases = store
        .claim_batch(&SweepId::new("children".into())?, 2, 60_000, count)
        .await?;
    super::verify(leases.len(), usize::from(count))?;
    let batch = leases
        .into_iter()
        .enumerate()
        .map(|(i, lease)| {
            let id = format!("r-{token}-{i}");
            let row =
                pages::observation(&id, [(2, Value::Int(i64::from(token)))], Exclusions::none())?;
            let mut page = if token == 5 {
                pages::terminal_page(lease, vec![row], 7)
            } else {
                pages::page(lease, vec![row], token, i64::from(token).saturating_add(2))
            };
            if (token == 3 && i == 2) || token == 4 {
                page.tags.push(TagObservation::new(
                    pages::key(&id)?,
                    TagCoverage::Complete,
                    vec![Tag::new("key", "value")?],
                )?);
            }
            Ok(page)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let label = format!("pages={count} token={token}");
    let before = counters(pool).await?;
    let start = Instant::now();
    let results = store.commit_pages(batch).await?;
    report(pool, before, start, &label).await?;
    super::verify(results.len(), usize::from(count))?;
    super::verify(
        results
            .iter()
            .all(|r| r.stats.resources_inserted == 1 && !r.repeated_token),
        true,
    )?;
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.kind_0 WHERE f_2=$1")
        .bind(i64::from(token))
        .fetch_one(pool)
        .await?;
    super::verify(rows, i64::from(count))?;
    Ok(())
}

#[tokio::test]
#[ignore = "controlled PostgreSQL probe, requires pg_stat_statements"]
async fn compare_sparse_tag_writes() -> TestResult {
    pages::run(sparse).await
}

async fn sparse(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    let first = pages::seed(store, "sparse").await?;
    let resource = pages::observation("sparse", [], Exclusions::none())?;
    store
        .commit_page(pages::page(first, vec![resource], 1, 2))
        .await?;
    let mut revision = 0_i64;
    for token in 2..=8 {
        let lease = pages::claim(store, "sparse", 3).await?;
        let mut page = pages::page(lease, vec![], token, i64::from(token).saturating_add(1));
        let tags = (0..100)
            .map(|n| {
                Tag::new(
                    format!("key{n:02}"),
                    if n == 0 {
                        token.to_string()
                    } else {
                        "same".into()
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        page.tags.push(TagObservation::new(
            pages::key("sparse")?,
            TagCoverage::Complete,
            tags,
        )?);
        let label = format!("tags=100 token={token}");
        let before = counters(pool).await?;
        let start = Instant::now();
        store.commit_page(page).await?;
        report(pool, before, start, &label).await?;
        let actual: (i64,i64,i64) = sqlx::query_as(
                "SELECT count(*), count(*) FILTER (WHERE tag_value=$1 OR (tag_key<>'key00' AND tag_value='same')),
                 (SELECT revision FROM inventory.projection_outbox) FROM inventory.tags"
            ).bind(token.to_string()).fetch_one(pool).await?;
        super::verify((actual.0, actual.1), (100, 100))?;
        super::verify(actual.2 > revision, true)?;
        revision = actual.2;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "controlled PostgreSQL probe, requires pg_stat_statements"]
async fn mixed_existing_and_copy_threshold_probe() -> TestResult {
    use inventory_engine::inventory::PgWriteConfig;
    use std::num::NonZeroUsize;
    pages::run(async |_, pool, url| {
        sqlx::query("CREATE EXTENSION pg_stat_statements")
            .execute(pool)
            .await?;
        let mut token = 0_u8;
        for threshold in [256, 1, usize::MAX] {
            let config = PgWriteConfig::new(1)?
                .with_copy_min_rows(NonZeroUsize::new(threshold).ok_or("zero threshold")?);
            let store = super::catalog_store::open_store(url, config).await?;
            if token == 0 {
                store.seed_works(&[pages::work("mixed", None)?]).await?;
            }
            let cases = if threshold == 256 {
                vec![(300, 0, 0), (300, 3, 0), (300, 30, 0), (300, 300, 0)]
            } else {
                vec![
                    (255, 0, 0),
                    (256, 0, 0),
                    (264, 0, 0),
                    (255, 0, 1024),
                    (256, 0, 1024),
                    (264, 0, 1024),
                ]
            };
            for (rows, existing, width) in cases {
                token = token.checked_add(2).ok_or("cursor overflow")?;
                mixed_write(
                    &store,
                    pool,
                    &format!("threshold={threshold}"),
                    token,
                    rows,
                    existing,
                    width,
                )
                .await?;
            }
            store.close().await;
        }
        Ok(())
    })
    .await
}

async fn mixed_write(
    store: &PgStore,
    pool: &PgPool,
    policy: &str,
    token: u8,
    rows: u32,
    existing: u32,
    width: usize,
) -> TestResult {
    let generate = |n: u32| {
        (0..n)
            .map(|i| {
                let id = format!("r-{token}-{i}");
                let payload = (width > 0).then(|| (5, Value::Bytes(vec![7; width])));
                pages::observation(&id, payload, Exclusions::none())
            })
            .collect::<TestResult<Vec<_>>>()
    };
    let at = i64::from(token);
    if existing > 0 {
        let first = pages::claim(store, "mixed", at).await?;
        let prior = token.checked_sub(1).ok_or("no prior token")?;
        store
            .commit_page(pages::page(
                first,
                generate(existing)?,
                prior,
                i64::from(prior),
            ))
            .await?;
    }
    let lease = pages::claim(store, "mixed", at).await?;
    let page = pages::page(lease, generate(rows)?, token, at);
    let bytes = page
        .observations
        .iter()
        .try_fold(0usize, |n, row| {
            n.checked_add(row.record().as_bytes().len())
        })
        .ok_or("size overflow")?;
    let label =
        format!("{policy} rows={rows} existing={existing} width={width} record_bytes={bytes}");
    let before = counters(pool).await?;
    let start = Instant::now();
    let result = store.commit_page(page).await?;
    report(pool, before, start, &label).await?;
    super::verify(
        result.stats.resources_inserted,
        u64::from(rows.checked_sub(existing).ok_or("bad ratio")?),
    )?;
    super::verify(result.stats.resources_changed, 0)?;
    check_mixed(pool, width, at, token, rows).await
}

async fn check_mixed(pool: &PgPool, width: usize, at: i64, token: u8, rows: u32) -> TestResult {
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER(WHERE coalesce(octet_length(f_5),0)=$1 AND f_4=k.id),
            count(*) FILTER(WHERE s.last_seen=$2 AND observed_sweep='mixed' AND missing_complete=0)
         FROM inventory.kind_0 k JOIN inventory.resource_scopes s USING(account,region,id)
         WHERE k.id LIKE $3",
    )
    .bind(i32::try_from(width)?)
    .bind(at)
    .bind(format!("r-{token}-%"))
    .fetch_one(pool)
    .await?;
    super::verify(counts, (i64::from(rows), i64::from(rows), i64::from(rows)))?;
    Ok(())
}

// Force one candidate to appear while the writer is waiting for its first
// group lock. Without the fresh snapshot the writer would miss us-west-2.
#[tokio::test]
#[ignore = "controlled PostgreSQL probe, requires pg_stat_statements"]
async fn concurrent_reference_churn_restarts_with_expanded_lock_domains() -> TestResult {
    for count in [1, 8, 32] {
        pages::run(async |store, pool, _| churn(store, pool, count).await).await?;
    }
    Ok(())
}

async fn churn(store: &PgStore, pool: &PgPool, count: u16) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    let lease = pages::seed(store, "source").await?;
    let parent = pages::observation("source", [], Exclusions::none())?;
    let mut parents = (0..count)
        .map(|i| pages::observation(&format!("p-{i}"), [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    parents.push(parent);
    store
        .commit_page(pages::terminal_page(lease, parents, 2))
        .await?;
    let works = (0..count)
        .map(|i| pages::work("churn", Some(pages::key(&format!("p-{i}"))?)))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let leases = store
        .claim_batch(&SweepId::new("churn".into())?, 3, 60_000, count)
        .await?;
    let batch = leases
        .into_iter()
        .enumerate()
        .map(|(i, lease)| {
            let row = pages::observation(&format!("r-{i}"), [], Exclusions::none())?;
            Ok(pages::page(lease, vec![row], 1, 4))
        })
        .collect::<TestResult<Vec<_>>>()?;
    let mut writer = pool.begin().await?;
    add_uncommitted_reference(&mut writer).await?;
    let before = counters(pool).await?;
    let (result, release) = tokio::join!(store.commit_pages(batch), async {
        super::locking::wait_for_lock_waiters(pool, 1, 0).await?;
        writer.commit().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    });
    release?;
    super::verify(result?.len(), usize::from(count))?;
    let after = counters(pool).await?;
    println!(
        "CHURN pages={count} discovery_including_wait_ms={:.4} discovery_calls={} retries={}",
        after.3 - before.3,
        delta(after.2, before.2)?,
        delta(after.4, before.4)?
    );
    super::verify(after.4.checked_sub(before.4), Some(1))?;
    super::verify(after.2.checked_sub(before.2), Some(4))?;
    Ok(())
}

async fn add_uncommitted_reference(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> TestResult {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended(ROW(account,region,kind)::text,14))
                FROM inventory.resources WHERE id='source'",
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query("WITH changed AS (
        INSERT INTO inventory.unresolved_refs(from_account,from_region,from_kind,from_id,target_scope,
                        target_kind,target_path,target_value,relation,source)
        SELECT account,region,kind,id,int4send(12)||convert_to(account,'UTF8')||int4send(9)||convert_to('us-west-2','UTF8'),
               kind,int4send(4),'other','related','fixture' FROM inventory.resources WHERE id='source'
        RETURNING from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source)
        INSERT INTO inventory.unresolved_ref_candidates SELECT changed.*,target_kind FROM changed")
        .execute(&mut **tx).await?;
    Ok(())
}
