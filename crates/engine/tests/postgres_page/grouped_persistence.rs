use super::{TestResult, pages};
use inventory_core::record::Value;
use inventory_engine::inventory::{PgStore, StoreError, SweepId};
use sqlx::PgPool;

const BATCHES: [usize; 6] = [1, 8, 32, 64, 128, 256];
const MAX_BATCH_STATEMENTS: i64 = 32;
// Includes lock discovery, completion, COPY setup and outbox flushing.
const MAX_RESOURCE_STATEMENTS: i64 = 52;

// The page-only terminal fast path applies one array-backed SQL statement to
// all compatible pages. Its query count must be independent of batch length.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn compatible_empty_terminal_pages_share_bounded_persistence_round_trips() -> TestResult {
    pages::run(check).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn compatible_resource_pages_share_kind_table_upsert_statements() -> TestResult {
    pages::run(check_resource_pages).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn grouped_resource_writes_match_single_page_reference_and_duplicate_fallback() -> TestResult
{
    pages::run(compare_grouped_and_reference).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn invalid_second_empty_page_leaves_both_parent_scopes_leased() -> TestResult {
    pages::run(async |store, pool, _| {
        let name = "empty-admission";
        let works = [
            pages::work(name, Some(pages::key("first")?))?,
            pages::work(name, Some(pages::key("second")?))?,
        ];
        store.seed_works(&works).await?;
        let first = pages::claim(store, name, 1).await?;
        let second = pages::claim(store, name, 1).await?;
        let batch = vec![
            pages::terminal_page(first, Vec::new(), 2),
            pages::terminal_page(second, Vec::new(), -1),
        ];
        let commit = store.commit_pages(batch).await;
        if !matches!(
            &commit,
            Err(StoreError::Invalid("page exceeds storage bounds"))
        ) {
            return Err(format!(
                "expected page bounds error, got {commit:?}"
            )
            .into());
        }
        let unchanged: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state=1 AND generation=1),
                    (SELECT count(*) FROM inventory.scope_outcomes WHERE sweep_id=$1)",
        )
        .bind(name)
        .fetch_one(pool)
        .await?;
        if unchanged != (2, 0) {
            return Err(format!(
                "expected both leases unchanged and no outcomes, got {unchanged:?}"
            )
            .into());
        }
        Ok(())
    })
    .await
}

async fn check(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    for count in BATCHES {
        let sweep_name = format!("grouped-empty-{count}");
        let sweep = SweepId::new(sweep_name.clone())?;
        let works = (0..count)
            .map(|index| {
                let parent = pages::key(&format!("parent-{index}"))?;
                pages::work(&sweep_name, Some(parent))
            })
            .collect::<TestResult<Vec<_>>>()?;
        store.seed_works(&works).await?;
        let limit = u16::try_from(count)?;
        let leases = store.claim_batch(&sweep, 1, 10_000, limit).await?;
        if leases.len() != count {
            return Err(format!("claimed {} of {count} seeded scopes", leases.len()).into());
        }
        let pages = leases
            .into_iter()
            .map(|lease| pages::terminal_page(lease, Vec::new(), 2))
            .collect();
        let before = calls(pool).await?;
        let advanced_before = terminal_advance_calls(pool).await?;
        let committed = commits(pool).await?;
        let outcomes = store.commit_pages(pages).await?;
        assert_eq!(commits(pool).await?.checked_sub(committed), Some(1));
        let statements = calls(pool)
            .await?
            .checked_sub(before)
            .ok_or("statement count underflow")?;
        let advance_calls = terminal_advance_calls(pool)
            .await?
            .checked_sub(advanced_before)
            .ok_or("terminal statement count underflow")?;
        println!(
            "GROUPED_EMPTY_PERSISTENCE pages={count} statements={statements} terminal_advance_statements={advance_calls}"
        );
        if outcomes.len() != count {
            return Err(format!("committed {} of {count} pages", outcomes.len()).into());
        }
        assert_eq!(advance_calls, 1, "batch size {count}");
        assert!(
            statements <= MAX_BATCH_STATEMENTS,
            "batch size {count} used {statements} SQL statements; budget is {MAX_BATCH_STATEMENTS}"
        );
        let persisted: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state=2), (SELECT count(*) FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='complete')",
        )
        .bind(&sweep_name)
        .fetch_one(pool)
        .await?;
        assert_eq!(persisted, (i64::try_from(count)?, i64::try_from(count)?));
    }
    Ok(())
}

async fn check_resource_pages(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    for count in BATCHES {
        let sweep_name = format!("grouped-resources-{count}");
        let sweep = SweepId::new(sweep_name.clone())?;
        ensure_parents(store, &sweep_name, count, "resource-parent").await?;
        let works = (0..count)
            .map(|index| {
                let parent = pages::key(&format!("resource-parent-{index}"))?;
                pages::work(&sweep_name, Some(parent))
            })
            .collect::<TestResult<Vec<_>>>()?;
        store.seed_works(&works).await?;
        let limit = u16::try_from(count)?;
        let leases = store.claim_batch(&sweep, 1, 10_000, limit).await?;
        if leases.len() != count {
            return Err(format!("claimed {} of {count} seeded scopes", leases.len()).into());
        }
        let batch = leases
            .into_iter()
            .enumerate()
            .map(|(index, lease)| {
                let observation = pages::observation(
                    &format!("grouped-resource-{count}-{index}"),
                    [],
                    inventory_core::record::Exclusions::none(),
                )?;
                Ok(pages::terminal_page(lease, vec![observation], 2))
            })
            .collect::<TestResult<Vec<_>>>()?;
        let before = kind_row_calls(pool).await?;
        let total_before = calls(pool).await?;
        let committed = commits(pool).await?;
        let outcomes = store.commit_pages(batch).await?;
        assert_eq!(commits(pool).await?.checked_sub(committed), Some(1));
        let total_statements = calls(pool)
            .await?
            .checked_sub(total_before)
            .ok_or("statement count underflow")?;
        let writes = kind_row_calls(pool)
            .await?
            .checked_sub(before)
            .ok_or("kind-row statement count underflow")?;
        assert!(
            total_statements <= MAX_RESOURCE_STATEMENTS,
            "{count} pages used {total_statements} statements"
        );
        assert_eq!(outcomes.len(), count);
        let inserted = outcomes.iter().try_fold(0_u64, |sum, result| {
            sum.checked_add(result.stats.resources_inserted)
                .ok_or("inserted resource count overflow")
        })?;
        assert_eq!(inserted, u64::try_from(count)?);
        assert_eq!(writes, 1, "batch size {count}");
        let persisted: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.resources WHERE id LIKE $1), (SELECT count(*) FROM inventory.kind_0 WHERE id LIKE $1), (SELECT count(*) FROM inventory.resource_facets WHERE id LIKE $1)",
        )
        .bind(format!("grouped-resource-{count}-%"))
        .fetch_one(pool)
        .await?;
        assert_eq!(
            persisted,
            (
                i64::try_from(count)?,
                i64::try_from(count)?,
                i64::try_from(count)?
            )
        );
        println!(
            "GROUPED_RESOURCE_PERSISTENCE pages={count} total_statements={total_statements} kind_table_upserts={writes}"
        );
    }
    Ok(())
}

async fn compare_grouped_and_reference(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    let count = 8_usize;
    let grouped = fixture_pages(store, "grouped-oracle", count, "oracle-resource", Some(1)).await?;
    let start_calls = calls(pool).await?;
    let grouped_outcomes = store.commit_pages(grouped).await?;
    let grouped_calls = calls(pool)
        .await?
        .checked_sub(start_calls)
        .ok_or("statement counter reset")?;
    let grouped_stats = grouped_outcomes
        .iter()
        .map(|result| result.stats)
        .collect::<Vec<_>>();
    let grouped_snapshot = snapshot(pool).await?;

    sqlx::query("TRUNCATE inventory.resources CASCADE")
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM inventory.projection_outbox")
        .execute(pool)
        .await?;
    let reference =
        fixture_pages(store, "reference-oracle", count, "oracle-resource", Some(1)).await?;
    let mut reference_stats = Vec::with_capacity(count);
    let start_calls = calls(pool).await?;
    let start_commits = commits(pool).await?;
    for page in reference {
        reference_stats.push(store.commit_page(page).await?.stats);
    }
    let reference_calls = calls(pool)
        .await?
        .checked_sub(start_calls)
        .ok_or("statement counter reset")?;
    assert_eq!(
        commits(pool).await?.checked_sub(start_commits),
        Some(i64::try_from(count)?)
    );
    assert!(grouped_calls < reference_calls);
    println!("GROUPED_ORACLE pages={count} grouped={grouped_calls} singleton={reference_calls}");
    assert_eq!(grouped_stats, reference_stats);
    assert_eq!(grouped_snapshot, snapshot(pool).await?);

    let unchanged =
        fixture_pages(store, "unchanged-oracle", count, "oracle-resource", Some(1)).await?;
    let before = kind_row_calls(pool).await?;
    let total_before = calls(pool).await?;
    let unchanged_outcomes = store.commit_pages(unchanged).await?;
    let total_statements = calls(pool)
        .await?
        .checked_sub(total_before)
        .ok_or("statement count underflow")?;
    let writes = kind_row_calls(pool)
        .await?
        .checked_sub(before)
        .ok_or("kind-row statement count underflow")?;
    assert!(total_statements <= MAX_RESOURCE_STATEMENTS);
    assert_eq!(writes, 0);
    assert!(
        unchanged_outcomes
            .iter()
            .all(|result| result.stats == Default::default())
    );
    println!(
        "GROUPED_UNCHANGED_PERSISTENCE pages={count} total_statements={total_statements} kind_table_upserts={writes}"
    );

    let changed = fixture_pages(store, "changed-oracle", count, "oracle-resource", Some(2)).await?;
    let before = kind_row_calls(pool).await?;
    let total_before = calls(pool).await?;
    let changed_outcomes = store.commit_pages(changed).await?;
    let total_statements = calls(pool)
        .await?
        .checked_sub(total_before)
        .ok_or("statement count underflow")?;
    let writes = kind_row_calls(pool)
        .await?
        .checked_sub(before)
        .ok_or("kind-row statement count underflow")?;
    assert!(total_statements <= MAX_RESOURCE_STATEMENTS);
    assert_eq!(writes, 1);
    assert!(
        changed_outcomes
            .iter()
            .all(|result| result.stats.resources_changed == 1)
    );
    println!(
        "GROUPED_CHANGED_PERSISTENCE pages={count} total_statements={total_statements} kind_table_upserts={writes}"
    );

    let changed_snapshot = snapshot(pool).await?;
    sqlx::query("TRUNCATE inventory.resources CASCADE")
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM inventory.projection_outbox")
        .execute(pool)
        .await?;
    let changed_reference = fixture_pages(
        store,
        "changed-reference",
        count,
        "oracle-resource",
        Some(2),
    )
    .await?;
    for page in changed_reference {
        store.commit_page(page).await?;
    }
    assert_eq!(changed_snapshot, snapshot(pool).await?);

    let duplicate_pages = fixture_duplicate_pages(store, "duplicate-fallback").await?;
    let before = kind_row_calls(pool).await?;
    let duplicate_outcomes = store.commit_pages(duplicate_pages).await?;
    let writes = kind_row_calls(pool)
        .await?
        .checked_sub(before)
        .ok_or("duplicate fallback statement count underflow")?;
    assert_eq!(duplicate_outcomes.len(), 2);
    assert_eq!(writes, 2, "duplicate identities stay on sequential path");
    Ok(())
}

async fn fixture_pages(
    store: &PgStore,
    sweep_name: &str,
    count: usize,
    id_prefix: &str,
    value: Option<i64>,
) -> TestResult<Vec<inventory_engine::inventory::PageCommit>> {
    let sweep = SweepId::new(sweep_name.to_owned())?;
    ensure_parents(store, sweep_name, count, "oracle-parent").await?;
    let works = (0..count)
        .map(|index| {
            let parent = pages::key(&format!("oracle-parent-{index}"))?;
            pages::work(sweep_name, Some(parent))
        })
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let limit = u16::try_from(count)?;
    let leases = store.claim_batch(&sweep, 1, 10_000, limit).await?;
    if leases.len() != count {
        return Err(format!("claimed {} of {count} seeded scopes", leases.len()).into());
    }
    leases
        .into_iter()
        .enumerate()
        .map(|(index, lease)| {
            let observation = pages::observation(
                &format!("{id_prefix}-{index}"),
                value.map(|value| (2, Value::Int(value))),
                inventory_core::record::Exclusions::none(),
            )?;
            Ok(pages::terminal_page(lease, vec![observation], 2))
        })
        .collect()
}

async fn fixture_duplicate_pages(
    store: &PgStore,
    sweep_name: &str,
) -> TestResult<Vec<inventory_engine::inventory::PageCommit>> {
    let sweep = SweepId::new(sweep_name.to_owned())?;
    ensure_parents(store, sweep_name, 2, "duplicate-parent").await?;
    let works = [0, 1]
        .into_iter()
        .map(|index| {
            let parent = pages::key(&format!("duplicate-parent-{index}"))?;
            pages::work(sweep_name, Some(parent))
        })
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let leases = store.claim_batch(&sweep, 1, 10_000, 2).await?;
    if leases.len() != 2 {
        return Err(format!("claimed {} of 2 seeded scopes", leases.len()).into());
    }
    leases
        .into_iter()
        .enumerate()
        .map(|(index, lease)| {
            let observation = pages::observation(
                "duplicate-resource",
                [(2, Value::Int(i64::try_from(index)?))],
                inventory_core::record::Exclusions::none(),
            )?;
            Ok(pages::terminal_page(lease, vec![observation], 2))
        })
        .collect()
}

async fn snapshot(
    pool: &PgPool,
) -> TestResult<(
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
)> {
    let resources =
        sqlx::query_scalar("SELECT to_jsonb(r)::text FROM inventory.resources r ORDER BY id")
            .fetch_all(pool)
            .await?;
    let kinds = sqlx::query_scalar("SELECT to_jsonb(k)::text FROM inventory.kind_0 k ORDER BY id")
        .fetch_all(pool)
        .await?;
    let facets = sqlx::query_scalar(
        "SELECT to_jsonb(f)::text FROM inventory.resource_facets f ORDER BY id,service,operation,source_key",
    )
    .fetch_all(pool)
    .await?;
    let outbox = sqlx::query_scalar(
        "SELECT jsonb_build_object('resource_key',encode(resource_key,'hex'),'deleted',deleted,'full_rebuild',full_rebuild)::text FROM inventory.projection_outbox ORDER BY resource_key",
    )
    .fetch_all(pool)
    .await?;
    let scopes = sqlx::query_scalar(
        "SELECT jsonb_build_object('account',account,'region',region,'kind',kind,'id',id,'scope_key',encode(scope_key,'hex'),'last_seen',last_seen,'missing_complete',missing_complete,'completed',completed_sweep <> '')::text FROM inventory.resource_scopes ORDER BY id,scope_key",
    )
    .fetch_all(pool)
    .await?;
    let parents = sqlx::query_scalar(
        "SELECT to_jsonb(p)::text FROM inventory.resource_parents p ORDER BY parent_id,child_id,scope_key",
    )
    .fetch_all(pool)
    .await?;
    Ok((resources, kinds, facets, outbox, scopes, parents))
}

async fn ensure_parents(store: &PgStore, sweep: &str, count: usize, prefix: &str) -> TestResult {
    let lease = pages::seed(store, &format!("{sweep}-parent-seed")).await?;
    let observations = (0..count)
        .map(|index| {
            pages::observation(
                &format!("{prefix}-{index}"),
                [],
                inventory_core::record::Exclusions::none(),
            )
        })
        .collect::<TestResult<Vec<_>>>()?;
    store
        .commit_page(pages::terminal_page(lease, observations, 2))
        .await?;
    Ok(())
}

async fn calls(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query NOT IN('BEGIN','BEGIN ISOLATION LEVEL READ COMMITTED','COMMIT','ROLLBACK') AND query NOT LIKE '%pg_stat_statements%'",
    )
    .fetch_one(pool)
    .await?)
}

async fn terminal_advance_calls(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query LIKE '%INSERT INTO scope_outcomes%'",
    )
    .fetch_one(pool)
    .await?)
}

async fn kind_row_calls(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND (query LIKE '%kind_rows_0 AS%' OR query LIKE '%INSERT INTO inventory.\"kind_0\"%')",
    )
    .fetch_one(pool)
    .await?)
}

async fn commits(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query='COMMIT'",
    ).fetch_one(pool).await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn late_outbox_failure_rolls_back_group_and_retry_matches_binary_copy() -> TestResult {
    use inventory_engine::inventory::{PgWriteConfig, StoreError};
    use std::num::NonZeroUsize;
    pages::run(async |store, pool, url| {
        let batch = fixture_pages(store, "retry-group", 8, "retry-child", Some(7)).await?;
        let before = snapshot(pool).await?;
        let retry = batch.iter().enumerate().map(|(index, page)| {
            let row = pages::observation(
                &format!("retry-child-{index}"),
                [(2, Value::Int(7))],
                inventory_core::record::Exclusions::none(),
            )?;
            Ok(pages::terminal_page(page.lease.clone(), vec![row], page.observed_at_ms))
        }).collect::<TestResult<Vec<_>>>()?;
        // Fail only at publication, after resource and terminal queue writes.
        sqlx::query("ALTER TABLE inventory.projection_outbox ADD CONSTRAINT block_publication CHECK (false) NOT VALID")
            .execute(pool).await?;
        let result = store.commit_pages(batch).await;
        if !matches!(result, Err(StoreError::Postgres(sqlx::Error::Database(ref error)))
            if error.constraint() == Some("block_publication")) {return Err("expected injected outbox failure".into());}
        if snapshot(pool).await? != before {return Err("outbox failure left resource changes".into());}
        let terminal: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE sweep_id='retry-group' AND state=2")
            .fetch_one(pool).await?;
        if terminal != 0 {return Err("outbox failure acknowledged pages".into());}
        sqlx::query("ALTER TABLE inventory.projection_outbox DROP CONSTRAINT block_publication")
            .execute(pool).await?;
        let grouped = store.commit_pages(retry).await?;
        let expected = snapshot(pool).await?;

        sqlx::query("TRUNCATE inventory.resources CASCADE").execute(pool).await?;
        sqlx::query("DELETE FROM inventory.projection_outbox").execute(pool).await?;
        let config = PgWriteConfig::default().with_copy_min_rows(NonZeroUsize::MIN);
        let direct = super::catalog_store::open_store(url, config).await?;
        let batch = fixture_pages(&direct, "direct-copy", 8, "retry-child", Some(7)).await?;
        let copied = direct.commit_pages(batch).await?;
        direct.close().await;
        if grouped.len() != 8 || copied.len() != grouped.len() {return Err("missing batch results".into());}
        for (left, right) in grouped.iter().zip(&copied) {
            if left.stats != right.stats {return Err("COPY change statistics differ".into());}
        }
        if snapshot(pool).await? != expected {return Err("COPY durable snapshot differs".into());}
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn grouped_continuations_keep_order_and_rollback_repeated_and_new_tokens() -> TestResult {
    pages::run(check_continuations).await
}

async fn retained_leases(
    store: &PgStore,
) -> TestResult<Vec<inventory_engine::inventory::WorkLease>> {
    let works = (0..4)
        .map(|i| pages::work("mixed-token", Some(pages::key(&format!("p-{i}"))?)))
        .collect::<TestResult<Vec<_>>>()?;
    let sweep = SweepId::new("mixed-token".into())?;
    store.seed_works(&works).await?;
    let leases = store.claim_batch(&sweep, 1, 60_000, 4).await?;
    super::verify(leases.len(), 4)?;
    let batch = leases
        .into_iter()
        .rev()
        .zip(1..=4)
        .map(|(lease, token)| pages::page(lease, vec![], token, 2))
        .collect();
    let first = store.commit_pages_keeping(batch, 60_000).await?;
    let mut next = Vec::new();
    for ((result, lease), token) in first.into_iter().zip(1..=4) {
        super::verify(!result.repeated_token, true)?;
        let lease = lease.ok_or("missing continuation")?;
        super::verify(lease.token(), Some([token].as_slice()))?;
        next.push(lease);
    }
    Ok(next)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn renewed_continuations_advance_the_locked_deadline_and_rollback_overflow() -> TestResult {
    pages::run(async |store, pool, _| {
        let leases = retained_leases(store).await?;
        let current: i64 = sqlx::query_scalar("SELECT max(lease_until) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        let renewed = current.checked_add(1000).ok_or("renewal overflow")?;
        let expiry = renewed.checked_add(1).ok_or("continuation overflow")?;
        sqlx::query("UPDATE inventory.work_queue SET lease_until=$1 WHERE state=1")
            .bind(renewed)
            .execute(pool)
            .await?;
        let mut leases = leases.into_iter();
        let mut serial = pages::page(
            leases.next().ok_or("missing serial lease")?,
            vec![],
            5,
            current,
        );
        serial
            .children
            .push(pages::work("mixed-token", Some(pages::key("new-child")?))?);
        let (_, serial_next) = store.commit_page_keeping(serial, 1).await?;
        let single = pages::page(
            leases.next().ok_or("missing single lease")?,
            vec![],
            5,
            current,
        );
        let (_, single_next) = store.commit_page_keeping(single, 1).await?;
        let batch = leases
            .map(|lease| pages::page(lease, vec![], 5, current))
            .collect();
        let grouped = store.commit_pages_keeping(batch, 1).await?;
        super::verify(grouped.len(), 2)?;
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.work_queue WHERE state=1 AND lease_until=$1",
        )
        .bind(expiry)
        .fetch_one(pool)
        .await?;
        super::verify(count, 4)?;
        let single_next = single_next.ok_or("missing retained lease")?;
        let expired = pages::terminal_page(single_next.clone(), vec![], expiry);
        assert!(matches!(
            store.commit_page(expired).await,
            Err(StoreError::StaleLease)
        ));
        store
            .commit_page(pages::terminal_page(single_next, vec![], renewed))
            .await?;
        sqlx::query("UPDATE inventory.work_queue SET lease_until=$1 WHERE state=1")
            .bind(i64::MAX)
            .execute(pool)
            .await?;
        let serial_next = serial_next.ok_or("missing serial continuation")?;
        let overflow = pages::page(serial_next.clone(), vec![], 6, renewed);
        assert!(matches!(
            store.commit_page_keeping(overflow, 1).await,
            Err(StoreError::Invalid("lease interval overflow"))
        ));
        let result = store
            .commit_page(pages::page(serial_next, vec![], 6, renewed))
            .await?;
        super::verify(result.repeated_token, false)?;
        for (_, next) in grouped {
            let repeat = pages::page(
                next.ok_or("missing grouped continuation")?,
                vec![],
                5,
                renewed,
            );
            let (result, retained) = store.commit_page_keeping(repeat, 1).await?;
            super::verify(result.repeated_token, true)?;
            super::verify(retained.is_none(), true)?;
        }
        Ok(())
    })
    .await
}

async fn check_continuations(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let next = retained_leases(store).await?;
    let prior: i64 = sqlx::query_scalar("SELECT min(lease_until) FROM inventory.work_queue")
        .fetch_one(pool)
        .await?;
    let observed = prior.checked_sub(10).ok_or("deadline underflow")?;
    let retry = || {
        next.iter()
            .cloned()
            .zip(1..=4)
            .map(|(lease, token)| match token {
                1 => pages::page(lease, vec![], 1, 3),
                2 => pages::terminal_page(lease, vec![], 3),
                _ => pages::page(lease, vec![], 5, observed.saturating_add(i64::from(token))),
            })
            .collect()
    };
    // A failure after token insertion must not consume either new cursor.
    sqlx::query("ALTER TABLE inventory.work_queue ADD CONSTRAINT block_update CHECK (token IS DISTINCT FROM decode('05','hex'))")
            .execute(pool).await?;
    super::verify(
        store.commit_pages_keeping(retry(), 60_000).await.is_err(),
        true,
    )?;
    sqlx::query("ALTER TABLE inventory.work_queue DROP CONSTRAINT block_update")
        .execute(pool)
        .await?;
    let results = store.commit_pages_keeping(retry(), 60_000).await?;
    super::verify(results.len(), 4)?;
    let mut final_pages = Vec::new();
    for ((result, lease), token) in results.into_iter().zip(1..=4) {
        super::verify(result.repeated_token, token == 1)?;
        super::verify(lease.is_some(), token >= 3)?;
        if let Some(lease) = lease {
            super::verify(lease.token(), Some([5].as_slice()))?;
            final_pages.push(pages::terminal_page(lease, vec![], prior));
        }
    }
    let actual: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.work_tokens),
            (SELECT count(*) FROM inventory.scope_outcomes WHERE outcome='partial'),
            (SELECT count(*) FROM inventory.scope_outcomes WHERE outcome='complete'),
            count(DISTINCT lease_until) FROM inventory.work_queue WHERE state=1",
    )
    .fetch_one(pool)
    .await?;
    super::verify(actual, (6, 1, 1, 2))?;
    super::verify(store.commit_pages(final_pages).await?.len(), 2)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn claim_snapshot_counts_pending_across_concurrent_seed_completion_and_recovery() -> TestResult
{
    pages::run(async |store, pool, _| {
        let work = |id: &str| pages::work("claim-depth", Some(pages::key(id)?));
        let sweep = SweepId::new("claim-depth".into())?;
        store.seed_works(&[work("a")?, work("b")?]).await?;
        let first = pages::claim(store, "claim-depth", 1).await?;
        super::verify(first.pending_work(), None)?;
        let done = pages::terminal_page(first, vec![], 2);
        let extra = [work("c")?];
        let (seed, completion, claim) = tokio::join!(
            store.seed_works(&extra),
            store.commit_page(done),
            store.claim_with_depth(&sweep, 2, 60_000)
        );
        seed?;
        completion?;
        // Either concurrent transaction may have committed before the claim
        // snapshot, but at least one original scope is always pending.
        let concurrent = claim?.ok_or("missing concurrent claim")?;
        super::verify(matches!(concurrent.pending_work(), Some(1..=3)), true)?;
        let next = store
            .claim_with_depth(&sweep, 3, 60_000)
            .await?
            .ok_or("missing next claim")?;
        super::verify(next.pending_work(), Some(2))?;
        super::verify(
            store.claim_with_depth(&sweep, 4, 60_000).await?.is_none(),
            true,
        )?;
        sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE state=1")
            .execute(pool)
            .await?;
        let recovered = store.claim_batch_with_depth(&sweep, 5, 60_000, 512).await?;
        super::verify(recovered.len(), 2)?;
        let mut depths = recovered.iter().map(|lease| lease.pending_work());
        super::verify(depths.next(), Some(Some(2)))?;
        super::verify(depths.next(), Some(None))?;
        let pages = recovered
            .into_iter()
            .map(|lease| pages::terminal_page(lease, vec![], 6))
            .collect();
        store.commit_pages(pages).await?;
        super::verify(store.sweep_summary(&sweep).await?.work_pending, 0)?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn adjacent_continuations_do_not_reorder_or_duplicate_shared_child_admission() -> TestResult {
    pages::run(check_child_admission).await
}

async fn check_child_admission(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let works = (0..6)
        .map(|i| pages::work("child-collision", Some(pages::key(&format!("p-{i}"))?)))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let sweep = SweepId::new("child-collision".into())?;
    let leases = store.claim_batch(&sweep, 1, 60_000, 6).await?;
    super::verify(leases.len(), 6)?;
    // Both producers must see the child before advancing. Adjacent
    // continuation groups on either side may not span these barriers.
    sqlx::raw_sql(
        "CREATE FUNCTION inventory.check_child() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
          IF NEW.token=decode('02','hex') AND NOT EXISTS (
              SELECT FROM inventory.work_queue WHERE generation=0 AND sweep_id=NEW.sweep_id
          ) THEN RAISE EXCEPTION 'child admission must precede advance'; END IF;
          RETURN NEW;
        END $$;
        CREATE TRIGGER child_first BEFORE UPDATE ON inventory.work_queue
        FOR EACH ROW EXECUTE FUNCTION inventory.check_child();",
    )
    .execute(pool)
    .await?;
    let mut batch = Vec::new();
    for (i, lease) in leases.into_iter().enumerate() {
        let producer = matches!(i, 2 | 3);
        let mut page = pages::page(lease, vec![], if producer { 2 } else { 1 }, 2);
        if producer {
            page.children
                .push(pages::work("child-collision", Some(pages::key("shared")?))?);
        }
        batch.push(page);
    }
    let results = store.commit_pages(batch).await?;
    super::verify(results.len(), 6)?;
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER(WHERE generation=0),
        count(*) FILTER(WHERE token IS NOT NULL) FROM inventory.work_queue WHERE state=0",
    )
    .fetch_one(pool)
    .await?;
    super::verify(counts, (7, 1, 6))
}
