use super::{
    Observation, RunContext, SuiteResult, elapsed,
    fixture::Fixture,
    types::{RetirementCase, Shape, Terminal},
    write,
};
use crate::pipeline_fixture;
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::ScopeOutcome};
use inventory_engine::inventory::{ChangeStats, PageCommit, ProjectionStore, SweepId, WorkSpec};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use std::{collections::BTreeMap, time::Instant};

pub(super) async fn run(
    case: &RetirementCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    write::seed(case.shape, catalog, fixture, context).await?;
    let before = content_digest(fixture, catalog).await?;
    if case.terminal == Terminal::EmptyTwice {
        let sweeps = prepare(case.shape, 1, fixture).await?;
        complete(&sweeps, Terminal::EmptyOnce, 2_000, fixture).await?;
        retained(case.shape, 1, &before, catalog, fixture).await?;
    }
    let sweeps = prepare(case.shape, 2, fixture).await?;
    let wal = fixture.wal_position().await?;
    let started = Instant::now();
    let calls = complete(&sweeps, case.terminal, 3_000, fixture).await?;
    let elapsed_ns = elapsed(started)?;
    let wal_bytes = fixture.wal_delta(wal).await?;
    let deleted = calls.iter().try_fold(0_u64, |sum, (stats, _)| {
        sum.checked_add(stats.resources_deleted)
            .ok_or("deletion counter overflow")
    })?;
    if case.terminal == Terminal::EmptyTwice {
        if deleted != u64::try_from(case.shape.resources()?)? {
            return Err("second authoritative miss did not retire every fixture resource".into());
        }
        retired(case.shape, catalog, fixture).await?;
    } else {
        if deleted != 0 {
            return Err("first miss or failed scope incorrectly retired resources".into());
        }
        retained(
            case.shape,
            i64::from(case.terminal == Terminal::EmptyOnce),
            &before,
            catalog,
            fixture,
        )
        .await?;
    }
    terminal_state(&sweeps, case.terminal, fixture).await?;
    Ok(Observation {
        elapsed_ns,
        operations: u64::from(case.shape.scopes),
        bytes: 0,
        checks: u64::try_from(case.shape.resources()?)?
            .saturating_add(u64::from(case.shape.scopes)),
        latencies_ns: calls.into_iter().map(|(_, latency)| latency).collect(),
        counters: BTreeMap::from([
            ("cluster_wal_insert_bytes".into(), wal_bytes),
            (
                "commit_transaction_calls".into(),
                u64::from(case.shape.scopes),
            ),
            (
                "initial_resources".into(),
                u64::try_from(case.shape.resources()?)?,
            ),
            ("deleted_resources".into(), deleted),
        ]),
    })
}

async fn prepare(shape: Shape, round: u8, fixture: &Fixture) -> SuiteResult<Vec<SweepId>> {
    stream::iter(0..usize::from(shape.scopes))
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .and_then(|index| async move {
            let scope = pipeline_fixture::scope(index)?;
            let sweep = SweepId::new(format!("suite-retire-{round}-{index}"))?;
            let work = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
            let selection = inventory_engine::inventory::SweepSelection::from_dimensions(
                inventory_engine::inventory::SweepSelectionMode::Full,
                scope.account().clone(),
                inventory_engine::inventory::SweepPartition::Aws,
                Vec::new(),
                &[],
            )?;
            let plan = inventory_engine::inventory::SweepPlan::new(
                selection,
                *fixture.store.registry().digest(),
                std::iter::once(work.scope()),
            )?;
            fixture
                .store
                .create_sweep_manifest_with_plan(&sweep, scope.account(), &plan)
                .await?;
            fixture.store.seed_works(&[work]).await?;
            Ok(sweep)
        })
        .try_collect()
        .await
}

async fn complete(
    sweeps: &[SweepId],
    terminal: Terminal,
    at: i64,
    fixture: &Fixture,
) -> SuiteResult<Vec<(ChangeStats, u64)>> {
    let outcomes = stream::iter(sweeps)
        .map(|sweep| terminal_call(sweep, terminal, at, fixture))
        .buffer_unordered(sweeps.len().min(8))
        .collect::<Vec<_>>()
        .await;
    outcomes.into_iter().collect()
}

async fn terminal_call(
    sweep: &SweepId,
    terminal: Terminal,
    at: i64,
    fixture: &Fixture,
) -> SuiteResult<(ChangeStats, u64)> {
    let lease = fixture
        .store
        .claim(sweep, at, 60_000)
        .await?
        .ok_or("terminal lease missing")?;
    let started = Instant::now();
    let stats = match terminal {
        Terminal::EmptyOnce | Terminal::EmptyTwice => {
            fixture
                .store
                .commit_page(PageCommit {
                    lease,
                    observations: Vec::new(),
                    edges: Vec::new(),
                    unresolved: Vec::new(),
                    tags: Vec::new(),
                    next_token: None,
                    continuation_digest: None,
                    children: Vec::new(),
                    done: true,
                    observed_at_ms: at,
                })
                .await?
                .stats
        }
        Terminal::Failed | Terminal::Inaccessible => {
            fixture
                .store
                .finish_scope(
                    lease,
                    if terminal == Terminal::Failed {
                        ScopeOutcome::Failed
                    } else {
                        ScopeOutcome::Inaccessible
                    },
                    at,
                    Some("deterministic benchmark terminal"),
                )
                .await?
        }
    };
    if stats.resources_inserted != 0 || stats.resources_changed != 0 {
        return Err("terminal-only call unexpectedly wrote resources".into());
    }
    Ok((stats, elapsed(started)?))
}

async fn retained(
    shape: Shape,
    misses: i64,
    before: &[u8; 32],
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
) -> SuiteResult {
    if content_digest(fixture, catalog).await? != *before {
        return Err("non-retiring terminal changed typed content or tags".into());
    }
    let state: (i64, i64) = sqlx::query_as("SELECT COUNT(*),COUNT(*) FILTER (WHERE missing_complete<>$1) FROM inventory.resource_scopes")
        .bind(misses).fetch_one(&fixture.pool).await?;
    if state != (i64::try_from(shape.resources()?)?, 0) {
        return Err("retained resources have incorrect authoritative-miss state".into());
    }
    Ok(())
}

async fn retired(shape: Shape, catalog: &RuntimeCatalog<'_>, fixture: &Fixture) -> SuiteResult {
    let remaining: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM inventory.resources)+(SELECT COUNT(*) FROM inventory.resource_scopes)+(SELECT COUNT(*) FROM inventory.resource_facets)+(SELECT COUNT(*) FROM inventory.tags)+(SELECT COUNT(*) FROM inventory.tag_observations)")
        .fetch_one(&fixture.pool).await?;
    let sql = format!("SELECT COUNT(*) FROM inventory.\"{}\"", table(catalog)?);
    let typed: i64 = sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_one(&fixture.pool)
        .await?;
    if remaining != 0 || typed != 0 {
        return Err("retirement left resource or typed/tag/facet rows behind".into());
    }
    let pending = fixture.store.drain_projection(u16::MAX).await?;
    let retired: Vec<_> = pending
        .iter()
        .filter(|entry| {
            entry
                .key
                .as_ref()
                .is_some_and(|key| key.kind.as_str() == "AWS::DynamoDB::Table")
        })
        .collect();
    if retired.len() != shape.resources()?
        || retired
            .iter()
            .any(|entry| !entry.deleted || entry.full_rebuild)
    {
        return Err("retirement did not publish exactly one tombstone per fixture resource".into());
    }
    Ok(())
}

async fn terminal_state(sweeps: &[SweepId], terminal: Terminal, fixture: &Fixture) -> SuiteResult {
    let ids: Vec<_> = sweeps.iter().map(SweepId::as_str).collect();
    let expected = match terminal {
        Terminal::EmptyOnce | Terminal::EmptyTwice => "complete",
        Terminal::Failed => "failed",
        Terminal::Inaccessible => "inaccessible",
    };
    let state: (i64, i64) = sqlx::query_as("SELECT COUNT(*),COUNT(*) FILTER (WHERE q.state<>2 OR q.lease_until<>0 OR o.outcome<>$2) FROM inventory.work_queue q JOIN inventory.scope_outcomes o USING(sweep_id,scope_key) WHERE q.sweep_id=ANY($1)")
        .bind(ids).bind(expected).fetch_one(&fixture.pool).await?;
    if state != (i64::try_from(sweeps.len())?, 0) {
        return Err("terminal queue or recorded outcome mismatch".into());
    }
    Ok(())
}

fn table<'a>(catalog: &'a RuntimeCatalog<'_>) -> SuiteResult<&'a str> {
    catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == "AWS::DynamoDB::Table")
        .map(|schema| schema.table().as_str())
        .ok_or_else(|| "DynamoDB typed table missing".into())
}

async fn content_digest(fixture: &Fixture, catalog: &RuntimeCatalog<'_>) -> SuiteResult<[u8; 32]> {
    let sql = format!(
        "SELECT account,id,record,content_hash,first_seen,last_changed FROM inventory.\"{}\" ORDER BY account COLLATE \"C\",id COLLATE \"C\"",
        table(catalog)?
    );
    let digest =
        sqlx::query_as::<_, (String, String, Vec<u8>, Vec<u8>, i64, i64)>(AssertSqlSafe(sql))
            .fetch(&fixture.pool)
            .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })
            .try_fold(
                Sha256::new(),
                |mut digest, (account, id, record, hash, first, changed)| async move {
                    for bytes in [
                        account.as_bytes(),
                        id.as_bytes(),
                        record.as_slice(),
                        hash.as_slice(),
                        &first.to_be_bytes(),
                        &changed.to_be_bytes(),
                    ] {
                        field(&mut digest, bytes)?;
                    }
                    Ok(digest)
                },
            )
            .await?;
    let inner_digest = sqlx::query_as::<_, (String, String, String, String)>("SELECT account,id,tag_key,tag_value FROM inventory.tags ORDER BY account COLLATE \"C\",id COLLATE \"C\",tag_key COLLATE \"C\"")
        .fetch(&fixture.pool).map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })
        .try_fold(digest, |mut item_digest, (account, id, key, value)| async move {
            for bytes in [account.as_bytes(), id.as_bytes(), key.as_bytes(), value.as_bytes()] { field(&mut item_digest, bytes)?; }
            Ok(item_digest)
        }).await?;
    let inner_digest_2 = digest_rows(
        fixture,
        "SELECT to_jsonb(r)::text FROM inventory.resources r ORDER BY account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\"",
        inner_digest,
    )
    .await?;
    let row_digest = digest_rows(
        fixture,
        "SELECT to_jsonb(t)::text FROM inventory.tag_observations t ORDER BY account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\"",
        inner_digest_2,
    )
    .await?;
    Ok(row_digest.finalize().into())
}

async fn digest_rows(fixture: &Fixture, sql: &str, digest: Sha256) -> SuiteResult<Sha256> {
    sqlx::query_scalar::<_, String>(AssertSqlSafe(sql))
        .fetch(&fixture.pool)
        .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })
        .try_fold(digest, |mut item_digest, row| async move {
            field(&mut item_digest, row.as_bytes())?;
            Ok(item_digest)
        })
        .await
}

fn field(digest: &mut Sha256, bytes: &[u8]) -> SuiteResult {
    digest.update(u64::try_from(bytes.len())?.to_be_bytes());
    digest.update(bytes);
    Ok(())
}
