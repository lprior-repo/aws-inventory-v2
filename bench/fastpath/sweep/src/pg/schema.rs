//! Schema: the bookkeeping tables, operation tables, `<table>_current` views and the
//! schema marker that lets a sweep skip all of it.
//!
//! Setup has two parts. [`reserve`] (needs the lock) creates the `sweeps` table, marks
//! stale runs abandoned and reserves this sweep's id: the chains need that id before
//! their first row. [`prepare`] brings the rest up to date. It runs concurrently with
//! collection, and writers wait for it.

use super::conn::db;
use super::{SCHEMA, qident, qualified, table_name};
use crate::{Error, Result};
use fastpath::OpEntry;
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;

/// Bumped when the bookkeeping layout changes by hand.
const LAYOUT_VERSION: u32 = 5;
/// Applied to DDL so a blocked catalog lock fails instead of hanging.
const DDL_LOCK_TIMEOUT: &str = "5s";

const SWEEPS_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.sweeps (\
    id bigserial PRIMARY KEY, account text, started_at timestamptz NOT NULL DEFAULT now(), \
    finished_at timestamptz, status text NOT NULL, regions text[] NOT NULL DEFAULT '{}', \
    resources int8 NOT NULL DEFAULT 0, requests int8 NOT NULL DEFAULT 0, \
    retries int8 NOT NULL DEFAULT 0, wall_ms int8 NOT NULL DEFAULT 0, report jsonb)";

const OUTCOMES_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.outcomes (\
    sweep_id int8 NOT NULL, service text NOT NULL, operation text NOT NULL, region text NOT NULL, \
    status text NOT NULL, error_code text, pages int4 NOT NULL, rows int8 NOT NULL, \
    bytes int8 NOT NULL, retries int4 NOT NULL, ms int8 NOT NULL)";

/// The shard of an outcome: NULL for an unsharded chain, else the shard's index. Added to
/// databases written before sharding.
const OUTCOMES_SHARD_DDL: &str =
    "ALTER TABLE fastsweep.outcomes ADD COLUMN IF NOT EXISTS shard text";

/// Rate-limit responses the chain received. NULL in outcomes written before lanes, which read as
/// zero. A scope with throttles in its latest successful sweep is planned whole next time.
const OUTCOMES_THROTTLES_DDL: &str =
    "ALTER TABLE fastsweep.outcomes ADD COLUMN IF NOT EXISTS throttles int4";

/// How the chain listed its scope: `filter`, `prefix`, `begins`, `exact` or `equals` for a
/// shard, `reconcile` for an unsharded chain of a reconcile sweep, NULL for a whole scope.
const OUTCOMES_SHARD_KIND_DDL: &str =
    "ALTER TABLE fastsweep.outcomes ADD COLUMN IF NOT EXISTS shard_kind text";

/// Current sweep per scope: one row per (account, table, region).
const SCOPE_STATE_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_state (\
    account text NOT NULL, table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    finished_at timestamptz NOT NULL, rows int8 NOT NULL, reconcile_count int8 NOT NULL DEFAULT 0, \
    CONSTRAINT scope_state_pkey PRIMARY KEY (account, table_name, region))";
const SCOPE_STATE_COUNTER_DDL: &str =
    "ALTER TABLE fastsweep.scope_state ADD COLUMN IF NOT EXISTS reconcile_count int8 NOT NULL DEFAULT 0";
/// Sweeps left in which a scope is still listed whole after a rate-limited sweep. A throttled
/// sweep sets it, every clean sweep of the scope decrements it. Existing rows read as 0.
const SCOPE_STATE_HOLD_DDL: &str = "ALTER TABLE fastsweep.scope_state ADD COLUMN IF NOT EXISTS throttle_hold int8 NOT NULL DEFAULT 0";

/// Sweeps in which each scope finished OK. Retention keeps the newest `--keep` per scope.
const SCOPE_HISTORY_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_history (\
    account text NOT NULL, table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    CONSTRAINT scope_history_pkey PRIMARY KEY (account, table_name, region, sweep_id))";

/// Marks sweeps whose orphaned operation rows were deleted, so later setups skip them.
const SWEEPS_PURGED_DDL: &str = "ALTER TABLE fastsweep.sweeps ADD COLUMN IF NOT EXISTS rows_purged boolean NOT NULL DEFAULT false";

/// Per account, the sweeps finalized so far. Retention trims `sweeps`, so this ordinal is what
/// the reconcile decision counts. Seeded from the sweeps still kept when it is first created.
const ACCOUNTS_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.accounts (\
    account text PRIMARY KEY, sweeps int8 NOT NULL)";

const ACCOUNTS_SEED: &str = "INSERT INTO fastsweep.accounts (account, sweeps) \
    SELECT account, count(*) FROM fastsweep.sweeps WHERE account IS NOT NULL GROUP BY account \
    ON CONFLICT (account) DO NOTHING";

const MARKER_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.schema_marker (\
    id int PRIMARY KEY CHECK (id = 1), marker text NOT NULL)";

const OUTCOMES_INDEX: &str = "CREATE INDEX IF NOT EXISTS outcomes_sweep ON fastsweep.outcomes (sweep_id); \
    CREATE INDEX IF NOT EXISTS scope_history_sweep ON fastsweep.scope_history (sweep_id)";

/// Upgrades from the layout without `account` in the scope tables. Runs in one transaction
/// when those tables lack the column. Scopes whose sweep has no account cannot be
/// attributed, so they are dropped; the next sweep of that scope reloads them.
const SCOPE_STATE_MIGRATION: &str = "\
    ALTER TABLE fastsweep.scope_state ADD COLUMN account text; \
    UPDATE fastsweep.scope_state s SET account = w.account FROM fastsweep.sweeps w WHERE w.id = s.sweep_id; \
    DELETE FROM fastsweep.scope_state WHERE account IS NULL; \
    ALTER TABLE fastsweep.scope_state ALTER COLUMN account SET NOT NULL; \
    ALTER TABLE fastsweep.scope_state DROP CONSTRAINT IF EXISTS scope_state_pkey; \
    ALTER TABLE fastsweep.scope_state ADD CONSTRAINT scope_state_pkey PRIMARY KEY (account, table_name, region)";

const SCOPE_HISTORY_MIGRATION: &str = "\
    ALTER TABLE fastsweep.scope_history ADD COLUMN account text; \
    UPDATE fastsweep.scope_history h SET account = w.account FROM fastsweep.sweeps w WHERE w.id = h.sweep_id; \
    DELETE FROM fastsweep.scope_history WHERE account IS NULL; \
    ALTER TABLE fastsweep.scope_history ALTER COLUMN account SET NOT NULL; \
    ALTER TABLE fastsweep.scope_history DROP CONSTRAINT IF EXISTS scope_history_pkey; \
    ALTER TABLE fastsweep.scope_history ADD CONSTRAINT scope_history_pkey PRIMARY KEY (account, table_name, region, sweep_id)";

/// Schema marker: a hash of every DDL statement and the codegen columns. When the
/// stored marker equals this one, setup runs no DDL at all.
pub fn schema_marker(ops: &[&'static OpEntry]) -> String {
    let mut text = format!("layout {LAYOUT_VERSION}\n");
    for ddl in [
        SWEEPS_DDL,
        OUTCOMES_DDL,
        OUTCOMES_SHARD_DDL,
        OUTCOMES_SHARD_KIND_DDL,
        OUTCOMES_THROTTLES_DDL,
        SCOPE_STATE_DDL,
        SCOPE_STATE_COUNTER_DDL,
        SCOPE_STATE_HOLD_DDL,
        SCOPE_HISTORY_DDL,
        SWEEPS_PURGED_DDL,
        ACCOUNTS_DDL,
        ACCOUNTS_SEED,
        MARKER_DDL,
        OUTCOMES_INDEX,
        SCOPE_STATE_MIGRATION,
        SCOPE_HISTORY_MIGRATION,
    ] {
        text.push_str(ddl);
        text.push('\n');
    }
    for entry in ops {
        let table = table_name(entry);
        text.push_str(&(entry.create_table)(&table));
        text.push_str(&(entry.copy_statement)(&table));
        let names: Vec<String> = entry.columns.iter().map(|(n, _)| (*n).to_owned()).collect();
        text.push_str(&current_view_sql(entry, &names));
        text.push('\n');
    }
    format!("v{LAYOUT_VERSION}-{:016x}", super::fnv1a(&text))
}

/// Creates the schema and the `sweeps` table, marks stale `running` sweeps `abandoned`
/// and reserves this sweep's id. Needs the sweep lock, which the caller holds.
pub async fn reserve(control: &Client) -> Result<i64> {
    control
        .batch_execute(&format!(
            "SET lock_timeout = {}; CREATE SCHEMA IF NOT EXISTS fastsweep; {SWEEPS_DDL}",
            super::literal(DDL_LOCK_TIMEOUT)
        ))
        .await
        .map_err(db)?;
    let row = control
        .query_one(
            "WITH abandon AS (UPDATE fastsweep.sweeps SET status = 'abandoned', finished_at = now() \
             WHERE status = 'running' RETURNING 1), \
             reserved AS (INSERT INTO fastsweep.sweeps (status) VALUES ('running') RETURNING id) \
             SELECT id FROM reserved",
            &[],
        )
        .await
        .map_err(db)?;
    row.try_get::<_, i64>(0).map_err(db)
}

/// Brings the schema up to date for `ops` and deletes orphan rows. The schema work is
/// skipped when the stored marker matches. Otherwise it runs in one transaction, which
/// also stores the marker. `current` is this sweep's id, which is never an orphan.
pub async fn prepare(control: &Client, ops: &[&'static OpEntry], current: i64) -> Result<()> {
    let want = schema_marker(ops);
    if stored_marker(control).await?.as_deref() != Some(want.as_str()) {
        control.batch_execute("BEGIN").await.map_err(db)?;
        match apply(control, ops, &want).await {
            Ok(()) => control.batch_execute("COMMIT").await.map_err(db)?,
            Err(e) => {
                let _ = control.batch_execute("ROLLBACK").await;
                return Err(e);
            }
        }
    }
    delete_orphans(control, ops, current).await
}

/// The stored marker, or `None` before the first setup (when the table does not exist).
async fn stored_marker(control: &Client) -> Result<Option<String>> {
    match control
        .query_opt(
            "SELECT marker FROM fastsweep.schema_marker WHERE id = 1",
            &[],
        )
        .await
    {
        Ok(row) => Ok(row.map(|r| r.get(0))),
        Err(e) if e.code() == Some(&SqlState::UNDEFINED_TABLE) => Ok(None),
        Err(e) => Err(db(e)),
    }
}

async fn apply(control: &Client, ops: &[&'static OpEntry], marker: &str) -> Result<()> {
    control
        .batch_execute(&format!(
            "{OUTCOMES_DDL}; {OUTCOMES_SHARD_DDL}; {OUTCOMES_SHARD_KIND_DDL}; {OUTCOMES_THROTTLES_DDL}; {SCOPE_STATE_DDL}; {SCOPE_STATE_COUNTER_DDL}; {SCOPE_STATE_HOLD_DDL}; {SCOPE_HISTORY_DDL}; {SWEEPS_PURGED_DDL}; {ACCOUNTS_DDL}; {MARKER_DDL}"
        ))
        .await
        .map_err(db)?;
    // The seed reads `sweeps`, so it runs after the bookkeeping tables exist and is a no-op
    // for accounts that already have an ordinal.
    control.batch_execute(ACCOUNTS_SEED).await.map_err(db)?;
    migrate_scope_tables(control).await?;
    for entry in ops {
        evolve_table(control, entry).await?;
    }
    for entry in ops {
        ensure_view(control, entry).await?;
    }
    control.batch_execute(OUTCOMES_INDEX).await.map_err(db)?;
    control
        .execute(
            "INSERT INTO fastsweep.schema_marker (id, marker) VALUES (1, $1) \
             ON CONFLICT (id) DO UPDATE SET marker = EXCLUDED.marker",
            &[&marker],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// The scope tables predate `account`. Upgrades them when the column is missing.
async fn migrate_scope_tables(control: &Client) -> Result<()> {
    if !has_column(control, "scope_state", "account").await? {
        control
            .batch_execute(SCOPE_STATE_MIGRATION)
            .await
            .map_err(db)?;
    }
    if !has_column(control, "scope_history", "account").await? {
        control
            .batch_execute(SCOPE_HISTORY_MIGRATION)
            .await
            .map_err(db)?;
    }
    Ok(())
}

async fn has_column(control: &Client, table: &str, column: &str) -> Result<bool> {
    let n: i64 = control
        .query_one(
            "SELECT count(*) FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = $2 AND column_name = $3",
            &[&SCHEMA, &table, &column],
        )
        .await
        .map_err(db)?
        .get(0);
    Ok(n > 0)
}

/// Columns of a table or view as (name, udt name), in column order.
async fn columns(control: &Client, relation: &str) -> Result<Vec<(String, String)>> {
    let rows = control
        .query(
            "SELECT column_name, udt_name FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = $2 ORDER BY ordinal_position",
            &[&SCHEMA, &relation],
        )
        .await
        .map_err(db)?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// Creates the operation table, or adds the codegen columns it lacks. Columns the table
/// has but codegen does not are left alone (COPY names its columns). A column whose
/// type differs is an error, because adding or dropping it would change the data.
async fn evolve_table(control: &Client, entry: &OpEntry) -> Result<()> {
    let table = entry.meta.table;
    let have = columns(control, table).await?;
    if have.is_empty() {
        control
            .batch_execute(&(entry.create_table)(&table_name(entry)))
            .await
            .map_err(db)?;
    } else {
        for &(name, sql_type) in entry.columns {
            match have.iter().find(|(n, _)| n == name) {
                None => {
                    let sql = format!(
                        "ALTER TABLE {} ADD COLUMN IF NOT EXISTS {} {}",
                        qualified(table),
                        qident(name),
                        sql_type
                    );
                    control.batch_execute(&sql).await.map_err(db)?;
                }
                Some((_, actual)) if canonical_type(actual) != canonical_type(sql_type) => {
                    return Err(type_conflict(table, name, actual, sql_type));
                }
                Some(_) => {}
            }
        }
    }
    let index = format!(
        "CREATE INDEX IF NOT EXISTS {} ON {} (region, sweep_id)",
        qident(&format!("{table}_rs")),
        qualified(table)
    );
    control.batch_execute(&index).await.map_err(db)?;
    // Orphan deletes and the final-transaction cleanup look rows up by sweep. This index
    // costs one full read of the table, once: it is created the first time setup runs
    // after it was added, and later setups find it and skip the build.
    let by_sweep = format!(
        "CREATE INDEX IF NOT EXISTS {} ON {} (sweep_id)",
        qident(&format!("{table}_sweep")),
        qualified(table)
    );
    control.batch_execute(&by_sweep).await.map_err(db)
}

/// Spelling of a type in `information_schema.udt_name` and in codegen's COLUMNS.
fn canonical_type(sql: &str) -> String {
    match sql.trim().to_ascii_lowercase().as_str() {
        "bigint" | "int8" => "int8".to_owned(),
        "integer" | "int4" => "int4".to_owned(),
        "boolean" | "bool" => "bool".to_owned(),
        "double precision" | "float8" => "float8".to_owned(),
        "timestamp with time zone" | "timestamptz" => "timestamptz".to_owned(),
        other => other.to_owned(),
    }
}

fn type_conflict(table: &str, column: &str, actual: &str, wanted: &str) -> Error {
    Error::Database(format!(
        "table {SCHEMA}.{table} has column {column} of type {actual}, but this fastsweep writes \
         {wanted}. Keep the old data and let the sweep add the new column: \
         ALTER TABLE {} RENAME COLUMN {} TO {}_old; then run fastsweep again",
        qualified(table),
        qident(column),
        column
    ))
}

/// Name of the scope's finish-time column in every `<table>_current` view.
const SCOPE_FINISHED: &str = "scope_finished_at";

/// The view's column list: the columns it has, with the table's new columns appended
/// after them, so `scope_finished_at` keeps its place and `CREATE OR REPLACE` applies.
/// A new view lists the table's columns, then `scope_finished_at`. `None` when a column
/// the view has is gone from the table: that needs a drop.
pub(crate) fn view_columns(have: &[String], table: &[String]) -> Option<Vec<String>> {
    let base: Vec<String> = if have.is_empty() {
        table
            .iter()
            .cloned()
            .chain(std::iter::once(SCOPE_FINISHED.to_owned()))
            .collect()
    } else {
        have.to_vec()
    };
    if base
        .iter()
        .any(|c| c != SCOPE_FINISHED && !table.contains(c))
    {
        return None;
    }
    let mut out = base;
    for c in table {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    Some(out)
}

/// The `<table>_current` view's SELECT for the given column list. Table columns come from
/// `t`, the scope's finish time from `s`. The join reaches `account` through `sweeps`, so
/// the view does not list it.
pub(crate) fn current_view_sql(entry: &OpEntry, view_columns: &[String]) -> String {
    let table = entry.meta.table;
    let mut select = Vec::with_capacity(view_columns.len() + 1);
    let mut has_scope = false;
    for c in view_columns {
        if c == SCOPE_FINISHED {
            has_scope = true;
            select.push("s.finished_at AS scope_finished_at".to_owned());
        } else {
            select.push(format!("t.{}", qident(c)));
        }
    }
    if !has_scope {
        select.push("s.finished_at AS scope_finished_at".to_owned());
    }
    format!(
        "SELECT {} FROM {} t JOIN {} w ON w.id = t.sweep_id \
         JOIN {} s ON s.account = w.account AND s.table_name = {} AND s.region = t.region \
         AND s.sweep_id = t.sweep_id",
        select.join(", "),
        qualified(table),
        qualified("sweeps"),
        qualified("scope_state"),
        super::literal(table)
    )
}

/// Creates `<table>_current`, or changes it. Columns the table gained are appended after
/// the view's own, so `CREATE OR REPLACE` applies. A column the table lost, or a changed
/// definition that `CREATE OR REPLACE` cannot take, drops and recreates the view. The
/// drop captures the view's grants, re-applies them and warns. A view that other objects
/// depend on is an error.
async fn ensure_view(control: &Client, entry: &OpEntry) -> Result<()> {
    let view = format!("{}_current", entry.meta.table);
    let view_ref = qualified(&view);
    let have: Vec<String> = columns(control, &view)
        .await?
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let table_names: Vec<String> = columns(control, entry.meta.table)
        .await?
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    if let Some(wanted) = view_columns(&have, &table_names) {
        let sql = current_view_sql(entry, &wanted);
        let verb = if have.is_empty() {
            "CREATE VIEW"
        } else {
            "CREATE OR REPLACE VIEW"
        };
        return control
            .batch_execute(&format!("{verb} {view_ref} AS {sql}"))
            .await
            .map_err(db);
    }
    // A column went away: recreate the view with the table's current columns.
    let wanted = view_columns(&[], &table_names).unwrap_or_default();
    let sql = current_view_sql(entry, &wanted);
    let grants = view_grants(control, &view).await?;
    if let Err(e) = control
        .batch_execute(&format!("DROP VIEW {view_ref}"))
        .await
    {
        return Err(
            if e.code() == Some(&SqlState::DEPENDENT_OBJECTS_STILL_EXIST) {
                Error::Database(format!(
                    "view {SCHEMA}.{view} must be recreated, but other objects depend on it; \
                 drop those objects (or the view) by hand, then run fastsweep again"
                ))
            } else {
                db(e)
            },
        );
    }
    control
        .batch_execute(&format!("CREATE VIEW {view_ref} AS {sql}"))
        .await
        .map_err(db)?;
    for grant in &grants {
        control.batch_execute(grant).await.map_err(db)?;
    }
    eprintln!(
        "fastsweep: warning: view {SCHEMA}.{view} was dropped and recreated because a column \
         left its table; {} grant(s) re-applied",
        grants.len()
    );
    Ok(())
}

/// The GRANT statements that recreate a view's privileges, read from its ACL. The
/// owner's own entry is skipped: the owner is the role running the DDL.
async fn view_grants(control: &Client, view: &str) -> Result<Vec<String>> {
    let rows = control
        .query(
            "SELECT a.privilege_type, a.grantee = 0, \
             CASE WHEN a.grantee = 0 THEN '' ELSE pg_get_userbyid(a.grantee)::text END, a.is_grantable \
             FROM pg_class c, aclexplode(c.relacl) a \
             WHERE c.oid = to_regclass($1) AND a.grantee <> c.relowner",
            &[&format!("{SCHEMA}.{}", qident(view))],
        )
        .await
        .map_err(db)?;
    let view_ref = qualified(view);
    Ok(rows
        .iter()
        .map(|r| {
            let privilege: String = r.get(0);
            let public: bool = r.get(1);
            let name: String = r.get(2);
            let grantee = if public {
                "PUBLIC".to_owned()
            } else {
                qident(&name)
            };
            let option = if r.get::<_, bool>(3) {
                " WITH GRANT OPTION"
            } else {
                ""
            };
            format!("GRANT {privilege} ON {view_ref} TO {grantee}{option}")
        })
        .collect())
}

/// Deletes the operation rows of sweeps that no scope points at, except the current one
/// and any still running. That covers failed and abandoned runs, and sweeps that lost
/// their history in a migration. Each cleaned sweep is marked `rows_purged`, so later
/// setups do not scan it again.
async fn delete_orphans(control: &Client, ops: &[&'static OpEntry], current: i64) -> Result<()> {
    let rows = control
        .query(
            "SELECT s.id FROM fastsweep.sweeps s WHERE s.id <> $1 AND s.status <> 'running' \
             AND NOT s.rows_purged \
             AND NOT EXISTS (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = s.id)",
            &[&current],
        )
        .await
        .map_err(db)?;
    let orphans: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
    if orphans.is_empty() {
        return Ok(());
    }
    for entry in ops {
        control
            .execute(
                &format!("DELETE FROM {} WHERE sweep_id = ANY($1)", table_name(entry)),
                &[&orphans],
            )
            .await
            .map_err(db)?;
    }
    control
        .execute(
            "UPDATE fastsweep.sweeps SET rows_purged = true WHERE id = ANY($1)",
            &[&orphans],
        )
        .await
        .map_err(db)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_changes_with_the_operation_set_and_is_stable() {
        let all = fastpath::ops::ALL;
        assert_eq!(schema_marker(all), schema_marker(all));
        assert!(schema_marker(all).starts_with(&format!("v{LAYOUT_VERSION}-")));
        let fewer = &all[..all.len() - 1];
        assert_ne!(schema_marker(all), schema_marker(fewer));
    }

    #[test]
    fn codegen_types_match_the_catalog_spelling() {
        assert_eq!(canonical_type("bigint"), canonical_type("int8"));
        assert_eq!(canonical_type("boolean"), canonical_type("bool"));
        assert_eq!(canonical_type("double precision"), canonical_type("float8"));
        assert_eq!(
            canonical_type("timestamp with time zone"),
            canonical_type("timestamptz")
        );
        assert_ne!(canonical_type("text"), canonical_type("jsonb"));
    }

    #[test]
    fn the_view_keeps_the_table_order_with_scope_finished_at_last() {
        let names: Vec<String> = ["sweep_id", "region", "account", "arn"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let sql = current_view_sql(&fastpath::ops::ALL[0], &names);
        assert!(
            sql.starts_with(
                "SELECT t.\"sweep_id\", t.\"region\", t.\"account\", t.\"arn\", \
                 s.finished_at AS scope_finished_at FROM"
            ),
            "{sql}"
        );
        assert!(
            sql.contains("JOIN \"fastsweep\".\"sweeps\" w ON w.id = t.sweep_id"),
            "{sql}"
        );
        assert!(sql.contains("s.account = w.account"), "{sql}");
    }

    #[test]
    fn new_table_columns_are_appended_after_scope_finished_at() {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        let have = names(&["a", "b", "scope_finished_at"]);
        assert_eq!(
            view_columns(&have, &names(&["a", "b", "c"])),
            Some(names(&["a", "b", "scope_finished_at", "c"]))
        );
        // A removed column needs a drop; a new view lists the table, then the scope time.
        assert_eq!(view_columns(&have, &names(&["a", "c"])), None);
        assert_eq!(
            view_columns(&[], &names(&["a", "b"])),
            Some(names(&["a", "b", "scope_finished_at"]))
        );
    }

    #[test]
    fn type_conflicts_name_the_table_column_and_a_fix() {
        let err = type_conflict("t1", "c1", "bytea", "text").to_string();
        assert!(
            err.contains("fastsweep.t1") && err.contains("c1") && err.contains("RENAME COLUMN"),
            "{err}"
        );
    }
}
