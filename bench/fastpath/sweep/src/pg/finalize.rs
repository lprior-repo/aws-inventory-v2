//! The sweep's one atomic step, and the work around it.
//!
//! [`finalize`] runs in one transaction. It deletes rows of chains that did not finish
//! OK and had flushed rows, moves each OK or unavailable scope to this sweep, records the
//! outcomes and completes the sweep row. Before this commit, no row of the sweep is
//! current. [`prune`] runs after the commit in its own bounded transaction, and a
//! failure there does not fail the sweep. [`mark_failed`] and [`delete_sweep_rows`]
//! handle the failure path.

use super::conn::db;
use super::qualified;
use crate::chain::{ChainResult, Status};
use crate::schedule::module_of;
use crate::{Error, Result};
use fastpath::OpEntry;
use std::collections::{BTreeMap, BTreeSet};
use tokio_postgres::Client;

/// What the final transaction writes.
pub struct Finish<'a> {
    pub sweep_id: i64,
    /// `complete` or `partial`.
    pub status: &'static str,
    /// The account every scope of this sweep belongs to.
    pub account: &'a str,
    pub regions: &'a [String],
    pub resources: i64,
    pub requests: i64,
    pub retries: i64,
    pub wall_ms: i64,
    pub report: serde_json::Value,
    /// Every chain result. Only recorded ones reach the outcomes table and scope state.
    pub outcomes: &'a [ChainResult],
}

/// Runs the final transaction and commits it. Returns the number of stale scopes of the
/// account (see [`stale_scopes`]). On any error it rolls back, and the caller marks the
/// sweep failed.
pub async fn finalize(control: &Client, f: &Finish<'_>) -> Result<u64> {
    control.batch_execute("BEGIN").await.map_err(db)?;
    match finalize_in_txn(control, f).await {
        Ok(stale) => {
            control.batch_execute("COMMIT").await.map_err(db)?;
            Ok(stale)
        }
        Err(e) => {
            rollback(control).await;
            Err(e)
        }
    }
}

async fn finalize_in_txn(c: &Client, f: &Finish<'_>) -> Result<u64> {
    // The first statement locks the sweep row. A failure path that runs at the same time
    // waits here; once this commits it sees `complete` and changes nothing. If it got the
    // lock first, the sweep is `failed` here and nothing is committed.
    let status: String = c
        .query_one(
            "SELECT status FROM fastsweep.sweeps WHERE id = $1 FOR UPDATE",
            &[&f.sweep_id],
        )
        .await
        .map_err(db)?
        .get(0);
    if status != "running" {
        return Err(Error::Sweep(format!(
            "sweep {} is {status}, so its results were not committed",
            f.sweep_id
        )));
    }
    let recorded: Vec<&ChainResult> = f.outcomes.iter().filter(|o| o.record).collect();
    let scopes = scopes_of(&recorded);
    delete_unfinished_rows(c, f.sweep_id, &scopes).await?;
    // Only whole scopes move. An unavailable scope keeps the rows and pointer it had: it is
    // not a fresh result, so it is neither partial nor a reason to drop old data.
    let whole: Vec<&Scope> = scopes.iter().filter(|s| s.whole).collect();
    if !whole.is_empty() {
        point_scopes(c, f.account, f.sweep_id, &whole).await?;
    }
    update_holds(c, f.account, &scopes).await?;
    insert_outcomes(c, f.sweep_id, &recorded).await?;
    c.execute(
        "UPDATE fastsweep.sweeps SET status = $2, finished_at = now(), account = $3, \
         regions = $4, resources = $5, requests = $6, retries = $7, wall_ms = $8, report = $9 \
         WHERE id = $1",
        &[
            &f.sweep_id,
            &f.status,
            &f.account,
            &f.regions,
            &f.resources,
            &f.requests,
            &f.retries,
            &f.wall_ms,
            &f.report,
        ],
    )
    .await
    .map_err(db)?;
    // The account's ordinal counts this sweep. Retention deletes old sweep rows, so the
    // reconcile decision reads this counter instead of counting `sweeps`.
    c.execute(
        "INSERT INTO fastsweep.accounts (account, sweeps) VALUES ($1, 1) \
         ON CONFLICT (account) DO UPDATE SET sweeps = fastsweep.accounts.sweeps + 1",
        &[&f.account],
    )
    .await
    .map_err(db)?;
    // Scopes this sweep selected and reached (an unavailable scope is not counted).
    let candidates: BTreeSet<(String, String)> = recorded
        .iter()
        .filter(|o| o.status != Status::Unavailable)
        .map(|o| (o.entry.meta.table.to_owned(), o.region.clone()))
        .collect();
    let stale = stale_scopes(c, f.account, &candidates).await?;
    c.execute(
        "UPDATE fastsweep.sweeps SET report = report || jsonb_build_object('stale_scopes', $2::int8) \
         WHERE id = $1",
        &[&f.sweep_id, &stale],
    )
    .await
    .map_err(db)?;
    Ok(u64::try_from(stale).unwrap_or(0))
}

/// Scopes of `account` among `candidates` (table, region) whose current sweep finished
/// before the third most recent completed sweep of that account. Counted inside the final
/// transaction, after this sweep is marked complete, so this sweep counts as the most
/// recent one.
async fn stale_scopes(
    c: &Client,
    account: &str,
    candidates: &BTreeSet<(String, String)>,
) -> Result<i64> {
    let tables: Vec<String> = candidates.iter().map(|(t, _)| t.clone()).collect();
    let regions: Vec<String> = candidates.iter().map(|(_, r)| r.clone()).collect();
    let stale: i64 = c
        .query_one(
            "SELECT count(*) FROM fastsweep.scope_state s \
             JOIN unnest($2::text[], $3::text[]) AS d(t, r) ON s.table_name = d.t AND s.region = d.r \
             WHERE s.account = $1 \
             AND s.finished_at < COALESCE((SELECT f.finished_at FROM fastsweep.sweeps f \
             WHERE f.account = $1 AND f.status IN ('complete', 'partial') \
             ORDER BY f.id DESC OFFSET 2 LIMIT 1), '-infinity'::timestamptz)",
            &[&account, &tables, &regions],
        )
        .await
        .map_err(db)?
        .get(0);
    Ok(stale)
}

/// The chains of one scope: a table in one region, possibly split into shard chains.
struct Scope<'a> {
    table: &'static str,
    region: &'a str,
    /// Every chain of the scope finished OK, so its rows may become current.
    whole: bool,
    /// Rows the chains flushed, summed over the shards.
    rows: u64,
    /// Rate-limit responses the chains received, summed over the shards.
    throttles: u64,
}

/// Groups recorded chains into scopes, in table and region order.
fn scopes_of<'a>(chains: &[&'a ChainResult]) -> Vec<Scope<'a>> {
    let mut by_key: BTreeMap<(&'static str, &'a str), Scope<'a>> = BTreeMap::new();
    for &chain in chains {
        let table = chain.entry.meta.table;
        let scope = by_key
            .entry((table, chain.region.as_str()))
            .or_insert(Scope {
                table,
                region: chain.region.as_str(),
                whole: true,
                rows: 0,
                throttles: 0,
            });
        scope.whole &= chain.status == Status::Ok;
        scope.rows += chain.rows;
        scope.throttles += u64::from(chain.throttles);
    }
    by_key.into_values().collect()
}

/// Rows of a scope that did not finish whole, and that flushed rows, are deleted: they must
/// never become current. A sharded scope with one failed shard loses the rows of the shards
/// that did finish too. One DELETE per table, for every such region at once.
async fn delete_unfinished_rows(c: &Client, sweep_id: i64, scopes: &[Scope<'_>]) -> Result<()> {
    let mut by_table: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for scope in scopes.iter().filter(|s| !s.whole && s.rows > 0) {
        by_table.entry(scope.table).or_default().push(scope.region);
    }
    for (table, regions) in by_table {
        let regions: Vec<String> = regions.into_iter().map(str::to_owned).collect();
        c.execute(
            &format!(
                "DELETE FROM {} WHERE sweep_id = $1 AND region = ANY($2)",
                qualified(table)
            ),
            &[&sweep_id, &regions],
        )
        .await
        .map_err(db)?;
    }
    Ok(())
}

/// Clean sweeps a scope stays listed whole after a sweep that saw rate limits. The planner
/// reads the counter through `learned::Learned::throttled`.
pub const THROTTLE_HOLD: i64 = 3;

/// Makes this sweep current for each OK or unavailable scope of `account`, and records
/// it in the scope history.
async fn point_scopes(
    c: &Client,
    account: &str,
    sweep_id: i64,
    scopes: &[&Scope<'_>],
) -> Result<()> {
    let tables: Vec<String> = scopes.iter().map(|s| s.table.to_owned()).collect();
    let regions: Vec<String> = scopes.iter().map(|s| s.region.to_owned()).collect();
    let rows: Vec<i64> = scopes
        .iter()
        .map(|s| i64::try_from(s.rows).unwrap_or(i64::MAX))
        .collect();
    c.execute(
        "INSERT INTO fastsweep.scope_state (account, table_name, region, sweep_id, finished_at, rows, reconcile_count) \
         SELECT $1, d.t, d.r, $2, now(), d.n, 1 FROM unnest($3::text[], $4::text[], $5::int8[]) AS d(t, r, n) \
         ON CONFLICT (account, table_name, region) DO UPDATE SET sweep_id = EXCLUDED.sweep_id, \
         finished_at = EXCLUDED.finished_at, rows = EXCLUDED.rows, \
         reconcile_count = fastsweep.scope_state.reconcile_count + 1",
        &[&account, &sweep_id, &tables, &regions, &rows],
    )
    .await
    .map_err(db)?;
    c.execute(
        "INSERT INTO fastsweep.scope_history (account, table_name, region, sweep_id) \
         SELECT $1, d.t, d.r, $2 FROM unnest($3::text[], $4::text[]) AS d(t, r) \
         ON CONFLICT DO NOTHING",
        &[&account, &sweep_id, &tables, &regions],
    )
    .await
    .map_err(db)?;
    Ok(())
}

/// Arms and counts down the throttle hold of each scope of this sweep, whatever its result.
/// A scope that saw a rate limit arms the hold even when it did not finish whole, because a
/// Whole plan is always correct and the planner must keep it that way after the failure. Only
/// a whole scope with no rate limit counts the hold down. A scope with no throttle and no
/// whole result leaves its hold as it was. A scope without a `scope_state` row has no learned
/// plan to hold, so the update finds nothing to change for it.
async fn update_holds(c: &Client, account: &str, scopes: &[Scope<'_>]) -> Result<()> {
    let armed: Vec<&Scope> = scopes.iter().filter(|s| s.throttles > 0).collect();
    let clean: Vec<&Scope> = scopes
        .iter()
        .filter(|s| s.whole && s.throttles == 0)
        .collect();
    set_holds(c, account, &armed, Hold::Arm).await?;
    set_holds(c, account, &clean, Hold::CountDown).await
}

/// What a hold update does to `throttle_hold`.
#[derive(Clone, Copy)]
enum Hold {
    Arm,
    CountDown,
}

/// Applies `hold` to each listed scope. The statement names only the parameters it uses.
async fn set_holds(c: &Client, account: &str, scopes: &[&Scope<'_>], hold: Hold) -> Result<()> {
    if scopes.is_empty() {
        return Ok(());
    }
    let tables: Vec<String> = scopes.iter().map(|s| s.table.to_owned()).collect();
    let regions: Vec<String> = scopes.iter().map(|s| s.region.to_owned()).collect();
    let sql = "UPDATE fastsweep.scope_state s SET throttle_hold = ";
    let join = "FROM unnest($2::text[], $3::text[]) AS d(t, r) \
                WHERE s.account = $1 AND s.table_name = d.t AND s.region = d.r";
    match hold {
        Hold::Arm => {
            c.execute(
                &format!("{sql}$4::int8 {join}"),
                &[&account, &tables, &regions, &THROTTLE_HOLD],
            )
            .await
        }
        Hold::CountDown => {
            c.execute(
                &format!("{sql}greatest(s.throttle_hold - 1, 0) {join}"),
                &[&account, &tables, &regions],
            )
            .await
        }
    }
    .map_err(db)?;
    Ok(())
}

/// One multi-row insert: each column is a parallel array, one element per chain.
async fn insert_outcomes(c: &Client, sweep_id: i64, chains: &[&ChainResult]) -> Result<()> {
    if chains.is_empty() {
        return Ok(());
    }
    let services: Vec<String> = chains.iter().map(|c| module_of(c.entry)).collect();
    let operations: Vec<String> = chains
        .iter()
        .map(|c| c.entry.meta.operation.to_owned())
        .collect();
    let regions: Vec<String> = chains.iter().map(|c| c.region.clone()).collect();
    let statuses: Vec<String> = chains
        .iter()
        .map(|c| c.status.as_str().to_owned())
        .collect();
    let shards: Vec<Option<String>> = chains
        .iter()
        .map(|c| c.shard.map(|i| i.to_string()))
        .collect();
    let kinds: Vec<Option<String>> = chains.iter().map(|c| c.kind.map(str::to_owned)).collect();
    let codes: Vec<Option<String>> = chains.iter().map(|c| c.error_code.clone()).collect();
    let pages: Vec<i32> = chains
        .iter()
        .map(|c| i32::try_from(c.pages).unwrap_or(i32::MAX))
        .collect();
    let rows: Vec<i64> = chains
        .iter()
        .map(|c| i64::try_from(c.rows).unwrap_or(i64::MAX))
        .collect();
    let bytes: Vec<i64> = chains
        .iter()
        .map(|c| i64::try_from(c.bytes).unwrap_or(i64::MAX))
        .collect();
    let retries: Vec<i32> = chains
        .iter()
        .map(|c| i32::try_from(c.retries).unwrap_or(i32::MAX))
        .collect();
    let throttles: Vec<i32> = chains
        .iter()
        .map(|c| i32::try_from(c.throttles).unwrap_or(i32::MAX))
        .collect();
    let ms: Vec<i64> = chains
        .iter()
        .map(|c| i64::try_from(c.elapsed().as_millis()).unwrap_or(i64::MAX))
        .collect();
    c.execute(
        "INSERT INTO fastsweep.outcomes (sweep_id, service, operation, region, status, error_code, \
         pages, rows, bytes, retries, ms, shard, shard_kind, throttles) \
         SELECT $1, d.svc, d.op, d.reg, d.st, d.code, d.pg, d.rw, d.by, d.re, d.ms, d.sh, d.kd, d.th \
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::int4[], \
         $8::int8[], $9::int8[], $10::int4[], $11::int8[], $12::text[], $13::text[], $14::int4[]) \
         AS d(svc, op, reg, st, code, pg, rw, by, re, ms, sh, kd, th)",
        &[
            &sweep_id,
            &services,
            &operations,
            &regions,
            &statuses,
            &codes,
            &pages,
            &rows,
            &bytes,
            &retries,
            &ms,
            &shards,
            &kinds,
            &throttles,
        ],
    )
    .await
    .map_err(db)?;
    Ok(())
}

/// Retention, after the commit, in its own transaction with short timeouts. Scope
/// history keeps the newest `keep` OK sweeps per scope (account, table, region), and
/// older rows of those sweeps go. With `forget_days`, scopes whose last OK sweep is older
/// than that go too, with their rows. History entries of tables outside `tables` (the
/// registry) are skipped, because their table is unknown. Sweep and outcome rows that
/// no scope points at are deleted, except `current`.
pub async fn prune(
    control: &Client,
    tables: &[&str],
    current: i64,
    keep: i64,
    forget_days: Option<i32>,
) -> Result<()> {
    control
        .batch_execute("BEGIN; SET LOCAL statement_timeout = '30s'; SET LOCAL lock_timeout = '2s'")
        .await
        .map_err(db)?;
    let registry: Vec<String> = tables.iter().map(|t| (*t).to_owned()).collect();
    let result = async {
        if let Some(days) = forget_days {
            forget_scopes(control, &registry, days).await?;
        }
        prune_history(control, &registry, keep).await?;
        // The newest non-complete sweeps keep their sweep and outcome rows for diagnosis.
        control
            .execute(
                "DELETE FROM fastsweep.outcomes o WHERE o.sweep_id <> $1 \
                 AND NOT EXISTS (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = o.sweep_id) \
                 AND o.sweep_id NOT IN (SELECT id FROM fastsweep.sweeps WHERE status NOT IN ('complete', 'partial') ORDER BY id DESC LIMIT 10)",
                &[&current],
            )
            .await
            .map_err(db)?;
        control
            .execute(
                "DELETE FROM fastsweep.sweeps s WHERE s.id <> $1 \
                 AND NOT EXISTS (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = s.id) \
                 AND s.id NOT IN (SELECT id FROM fastsweep.sweeps WHERE status NOT IN ('complete', 'partial') ORDER BY id DESC LIMIT 10)",
                &[&current],
            )
            .await
            .map_err(db)?;
        Ok::<(), Error>(())
    }
    .await;
    match result {
        Ok(()) => control.batch_execute("COMMIT").await.map_err(db),
        Err(e) => {
            rollback(control).await;
            Err(e)
        }
    }
}

/// Deletes scopes not OK for `days` days, with their rows, history and state.
async fn forget_scopes(c: &Client, registry: &[String], days: i32) -> Result<()> {
    let stale = c
        .query(
            "SELECT account, table_name, region FROM fastsweep.scope_state \
             WHERE finished_at < now() - make_interval(days => $1) AND table_name = ANY($2)",
            &[&days, &registry],
        )
        .await
        .map_err(db)?;
    let mut accounts = Vec::with_capacity(stale.len());
    let mut tables = Vec::with_capacity(stale.len());
    let mut regions = Vec::with_capacity(stale.len());
    for row in &stale {
        let (account, table, region): (String, String, String) =
            (row.get(0), row.get(1), row.get(2));
        c.execute(
            &format!(
                "DELETE FROM {} t WHERE t.region = $1 AND t.sweep_id IN \
                 (SELECT h.sweep_id FROM fastsweep.scope_history h \
                  WHERE h.account = $2 AND h.table_name = $3 AND h.region = $1)",
                qualified(&table)
            ),
            &[&region, &account, &table],
        )
        .await
        .map_err(db)?;
        accounts.push(account);
        tables.push(table);
        regions.push(region);
    }
    if accounts.is_empty() {
        return Ok(());
    }
    c.execute(
        "DELETE FROM fastsweep.scope_history h USING unnest($1::text[], $2::text[], $3::text[]) AS d(a, t, r) \
         WHERE h.account = d.a AND h.table_name = d.t AND h.region = d.r",
        &[&accounts, &tables, &regions],
    )
    .await
    .map_err(db)?;
    c.execute(
        "DELETE FROM fastsweep.scope_state s USING unnest($1::text[], $2::text[], $3::text[]) AS d(a, t, r) \
         WHERE s.account = d.a AND s.table_name = d.t AND s.region = d.r",
        &[&accounts, &tables, &regions],
    )
    .await
    .map_err(db)?;
    Ok(())
}

/// Keeps the newest `keep` sweeps of each scope in history and deletes the rest, with
/// their rows in the operation tables.
async fn prune_history(c: &Client, registry: &[String], keep: i64) -> Result<()> {
    let stale = c
        .query(
            "WITH ranked AS (SELECT account, table_name, region, sweep_id, \
             row_number() OVER (PARTITION BY account, table_name, region ORDER BY sweep_id DESC) AS rn \
             FROM fastsweep.scope_history WHERE table_name = ANY($2)) \
             SELECT account, table_name, region, sweep_id FROM ranked WHERE rn > $1",
            &[&keep, &registry],
        )
        .await
        .map_err(db)?;
    if stale.is_empty() {
        return Ok(());
    }
    let mut by_table: BTreeMap<String, (Vec<String>, Vec<i64>)> = BTreeMap::new();
    let mut history: (Vec<String>, Vec<String>, Vec<String>, Vec<i64>) = Default::default();
    for row in &stale {
        let (account, table, region, sweep): (String, String, String, i64) =
            (row.get(0), row.get(1), row.get(2), row.get(3));
        let entry = by_table.entry(table.clone()).or_default();
        entry.0.push(region.clone());
        entry.1.push(sweep);
        history.0.push(account);
        history.1.push(table);
        history.2.push(region);
        history.3.push(sweep);
    }
    for (table, (regions, sweeps)) in &by_table {
        c.execute(
            &format!(
                "DELETE FROM {} t USING unnest($1::text[], $2::int8[]) AS d(r, s) \
                 WHERE t.region = d.r AND t.sweep_id = d.s",
                qualified(table)
            ),
            &[regions, sweeps],
        )
        .await
        .map_err(db)?;
    }
    c.execute(
        "DELETE FROM fastsweep.scope_history h \
         USING unnest($1::text[], $2::text[], $3::text[], $4::int8[]) AS d(a, t, r, s) \
         WHERE h.account = d.a AND h.table_name = d.t AND h.region = d.r AND h.sweep_id = d.s",
        &[&history.0, &history.1, &history.2, &history.3],
    )
    .await
    .map_err(db)?;
    Ok(())
}

/// Rolls back the open transaction. A failed ROLLBACK is logged: the sweep is
/// already failing, and the connection closing aborts the transaction anyway.
pub async fn rollback(control: &Client) {
    if let Err(e) = control.batch_execute("ROLLBACK").await {
        eprintln!("fastsweep: rollback failed: {e}");
    }
}

/// Marks a running (or already failed) sweep failed. Returns whether this call marked it.
/// A sweep whose final transaction committed is `complete`, so nothing changes and the
/// caller must keep its rows. A commit in flight holds the sweep row lock, so this call
/// waits for it and then sees `complete`.
pub async fn mark_failed(control: &Client, sweep_id: i64, message: &str) -> Result<bool> {
    let report = serde_json::json!({ "error": message });
    let row = control
        .query_opt(
            "UPDATE fastsweep.sweeps SET status = 'failed', finished_at = now(), report = $2 \
             WHERE id = $1 AND status IN ('running', 'failed') RETURNING id",
            &[&sweep_id, &report],
        )
        .await
        .map_err(db)?;
    Ok(row.is_some())
}

/// Best-effort cleanup after a failure: deletes the rows this sweep wrote to every
/// operation table. Nothing is deleted for a sweep that a scope points at, so a
/// commit that raced the failure is safe. Returns the first error, after trying all tables.
pub async fn delete_sweep_rows(
    control: &Client,
    ops: &[&'static OpEntry],
    sweep_id: i64,
) -> Result<()> {
    let mut first_error = None;
    for entry in ops {
        let sql = format!(
            "DELETE FROM {} WHERE sweep_id = $1 AND NOT EXISTS \
             (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = $1)",
            super::table_name(entry)
        );
        if let Err(e) = control.execute(&sql, &[&sweep_id]).await
            && first_error.is_none()
        {
            first_error = Some(db(e));
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
