//! PostgreSQL sink.
//!
//! Model. Every sweep reserves an id in `fastsweep.sweeps` before its first row. Chains
//! hand their rows to writer connections, which load them with binary COPY in short
//! autocommit transactions while the sweep runs. Those rows are not visible yet: a
//! `<table>_current` view shows only rows whose (account, table, region) scope points at
//! their sweep, and only the final transaction moves those pointers (`scope_state`,
//! `scope_history`). So a reader sees the previous sweep until the commit, and a failed
//! sweep leaves nothing visible. Rows that nobody points at are orphans; the next
//! sweep's setup deletes them, and a failing sweep tries to delete its own.
//!
//! Scope key: (account, table, region). Two accounts can share one database.
//!
//! Connection roles. The control connection holds the sweep's advisory lock for the
//! whole sweep and runs setup, the final transaction, retention and failure handling.
//! Writer connections only COPY.

pub mod conn;
pub mod finalize;
pub mod learned;
pub mod schema;
pub mod writer;

pub use conn::{SslChoice, connect, parse_url, tls_for};
pub use finalize::{Finish, delete_sweep_rows, finalize, mark_failed, prune, rollback};
pub use schema::{prepare, reserve, schema_marker};
pub use writer::{Setup, Writers};

use crate::{Error, Result};
use fastpath::OpEntry;
use tokio_postgres::Client;

pub const SCHEMA: &str = "fastsweep";
/// Per-writer session fence used to prove backend shutdown before cleanup.
pub fn writer_fence_key(sweep_id: i64, writer: usize) -> i64 {
    sweep_id
        .wrapping_mul(131)
        .wrapping_add(i64::try_from(writer).unwrap_or(i64::MAX))
}
/// Session advisory lock key that keeps two sweeps from running against one database.
const SWEEP_LOCK: i64 = 0x6673_7765_6570;
/// Statement timeout of the control connection: setup, the final transaction and retention.
const CONTROL_STATEMENT_TIMEOUT: &str = "300s";
/// Quoted SQL identifier. Quotes inside the name are doubled.
pub fn qident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Quoted SQL string literal.
pub fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Quoted `"fastsweep"."<table>"` for an operation's table.
pub fn qualified(table: &str) -> String {
    format!("{}.{}", qident(SCHEMA), qident(table))
}

/// Qualified table of an operation.
pub fn table_name(entry: &OpEntry) -> String {
    qualified(entry.meta.table)
}

/// Opens the control connection and takes the sweep lock on it. The lock lives as
/// long as this connection. A second sweep fails at once rather than waiting.
pub async fn open_control(
    config: &tokio_postgres::Config,
    choice: SslChoice,
    tls: Option<std::sync::Arc<rustls::ClientConfig>>,
) -> Result<Client> {
    let client = connect(config, choice, tls).await?;
    client
        .batch_execute(&format!(
            "SET statement_timeout = {}",
            literal(CONTROL_STATEMENT_TIMEOUT)
        ))
        .await
        .map_err(conn::db)?;
    lock_sweep(&client).await?;
    Ok(client)
}

/// Takes the sweep lock on `control`. Call it before [`reserve`].
async fn lock_sweep(control: &Client) -> Result<()> {
    let locked: bool = control
        .query_one("SELECT pg_try_advisory_lock($1)", &[&SWEEP_LOCK])
        .await
        .map_err(conn::db)?
        .get(0);
    if locked {
        Ok(())
    } else {
        Err(Error::Database(
            "another fastsweep is running against this database (advisory lock held)".into(),
        ))
    }
}

/// 64-bit FNV-1a. Used for the schema marker, not for anything secret.
pub(crate) fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in text.as_bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
