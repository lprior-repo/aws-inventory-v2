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
const LAYOUT_VERSION: u32 = 2;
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

/// Current sweep per scope: one row per (account, table, region).
const SCOPE_STATE_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_state (\
    account text NOT NULL, table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    finished_at timestamptz NOT NULL, rows int8 NOT NULL, \
    CONSTRAINT scope_state_pkey PRIMARY KEY (account, table_name, region))";

/// Sweeps in which each scope finished OK. Retention keeps the newest `--keep` per scope.
const SCOPE_HISTORY_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_history (\
    account text NOT NULL, table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    CONSTRAINT scope_history_pkey PRIMARY KEY (account, table_name, region, sweep_id))";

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
        SCOPE_STATE_DDL,
        SCOPE_HISTORY_DDL,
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
            "{OUTCOMES_DDL}; {SCOPE_STATE_DDL}; {SCOPE_HISTORY_DDL}; {MARKER_DDL}"
        ))
        .await
        .map_err(db)?;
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
    control.batch_execute(&index).await.map_err(db)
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

/// The columns a `<table>_current` view exposes after its two meta columns: the table's
/// columns in order, without `account`. An operation with its own `account` member (STS
/// GetCallerIdentity) would clash with the view's `account`, and holds the same value.
pub(crate) fn view_data_columns(table_columns: &[String]) -> Vec<String> {
    table_columns
        .iter()
        .filter(|c| c.as_str() != "account")
        .cloned()
        .collect()
}

/// The `<table>_current` view. Its columns come first in a fixed order, so a view for
/// a table that gained columns only appends to it, and `CREATE OR REPLACE` applies.
pub(crate) fn current_view_sql(entry: &OpEntry, table_columns: &[String]) -> String {
    let table = entry.meta.table;
    let data: Vec<String> = view_data_columns(table_columns)
        .iter()
        .map(|c| format!("t.{}", qident(c)))
        .collect();
    let data = if data.is_empty() {
        String::new()
    } else {
        format!(", {}", data.join(", "))
    };
    format!(
        "SELECT s.finished_at AS scope_finished_at, w.account AS account{data} \
         FROM {} t \
         JOIN {} w ON w.id = t.sweep_id \
         JOIN {} s ON s.account = w.account AND s.table_name = {} AND s.region = t.region \
         AND s.sweep_id = t.sweep_id",
        qualified(table),
        qualified("sweeps"),
        qualified("scope_state"),
        super::literal(table)
    )
}

/// Creates `<table>_current`, or changes it. Appending columns uses `CREATE OR REPLACE`.
/// Any other change recreates the view, which fails clearly when other objects depend on it.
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
    let wanted: Vec<String> = ["scope_finished_at", "account"]
        .into_iter()
        .map(str::to_owned)
        .chain(view_data_columns(&table_names))
        .collect();
    let sql = current_view_sql(entry, &table_names);
    if have.is_empty() {
        return control
            .batch_execute(&format!("CREATE VIEW {view_ref} AS {sql}"))
            .await
            .map_err(db);
    }
    if wanted.starts_with(&have) {
        return control
            .batch_execute(&format!("CREATE OR REPLACE VIEW {view_ref} AS {sql}"))
            .await
            .map_err(db);
    }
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
        .map_err(db)
}

/// Deletes rows of sweeps that failed or were abandoned and that no scope points at.
/// Those are the orphans of an interrupted sweep. The current sweep is never touched.
async fn delete_orphans(control: &Client, ops: &[&'static OpEntry], current: i64) -> Result<()> {
    let rows = control
        .query(
            "SELECT s.id FROM fastsweep.sweeps s WHERE s.id <> $1 \
             AND s.status IN ('failed', 'abandoned') \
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_changes_with_the_operation_set_and_is_stable() {
        let all = fastpath::ops::ALL;
        assert_eq!(schema_marker(all), schema_marker(all));
        assert!(schema_marker(all).starts_with("v2-"));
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
    fn the_view_lists_its_meta_columns_first_and_never_repeats_account() {
        let names: Vec<String> = ["sweep_id", "region", "account", "arn"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let sql = current_view_sql(&fastpath::ops::ALL[0], &names);
        assert!(
            sql.starts_with("SELECT s.finished_at AS scope_finished_at, w.account AS account, t.\"sweep_id\", t.\"region\", t.\"arn\" FROM"),
            "{sql}"
        );
        assert!(!sql.contains("t.\"account\""), "{sql}");
        assert!(
            sql.contains("JOIN \"fastsweep\".\"sweeps\" w ON w.id = t.sweep_id"),
            "{sql}"
        );
        assert_eq!(view_data_columns(&names), ["sweep_id", "region", "arn"]);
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
