//! PostgreSQL sink: TLS and `sslmode`, schema and per-scope views, the writer
//! that streams batches with binary COPY, and the one transaction that finishes
//! a sweep.
//!
//! Currency is per scope (an operation table and a region). A scope's current
//! rows come from the latest sweep in which its chain finished OK. `scope_state`
//! names that sweep for each scope, and each `<table>_current` view joins on it.

use crate::chain::{Batch, BufferPool, ChainResult, Status};
use crate::schedule::module_of;
use crate::{Error, Result};
use bytes::Buf;
use fastpath::OpEntry;
use futures_util::SinkExt;
use rustls::RootCertStore;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_postgres::config::SslMode;
use tokio_postgres::{Client, Config, Connection, NoTls};

pub const SCHEMA: &str = "fastsweep";
/// PGCOPY trailer: field count -1.
const TRAILER: [u8; 2] = (-1i16).to_be_bytes();
/// Session advisory lock key that keeps two sweeps from running against one database.
const SWEEP_LOCK: i64 = 0x6673_7765_6570;
/// Applied to DDL so a blocked catalog lock fails instead of hanging.
const DDL_LOCK_TIMEOUT: &str = "5s";
/// Applied with SET LOCAL around each COPY only, so a stuck COPY cannot hold the transaction forever.
const COPY_STATEMENT_TIMEOUT: &str = "120s";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

const SWEEPS_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.sweeps (\
    id bigserial PRIMARY KEY, account text, started_at timestamptz NOT NULL DEFAULT now(), \
    finished_at timestamptz, status text NOT NULL, regions text[] NOT NULL DEFAULT '{}', \
    resources int8 NOT NULL DEFAULT 0, requests int8 NOT NULL DEFAULT 0, \
    retries int8 NOT NULL DEFAULT 0, wall_ms int8 NOT NULL DEFAULT 0, report jsonb)";

const OUTCOMES_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.outcomes (\
    sweep_id int8 NOT NULL, service text NOT NULL, operation text NOT NULL, region text NOT NULL, \
    status text NOT NULL, error_code text, pages int4 NOT NULL, rows int8 NOT NULL, \
    bytes int8 NOT NULL, retries int4 NOT NULL, ms int8 NOT NULL)";

/// Current sweep per scope. One row per (table, region).
const SCOPE_STATE_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_state (\
    table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    finished_at timestamptz NOT NULL, rows int8 NOT NULL, PRIMARY KEY (table_name, region))";

/// Sweeps in which each scope finished OK. Retention keeps the newest `--keep` per scope.
const SCOPE_HISTORY_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.scope_history (\
    table_name text NOT NULL, region text NOT NULL, sweep_id int8 NOT NULL, \
    PRIMARY KEY (table_name, region, sweep_id))";

/// Bumped when the view layout changes, so the marker check recreates existing views.
const VIEW_FORMAT: u32 = 1;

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

fn db(e: tokio_postgres::Error) -> Error {
    Error::Database(e.to_string())
}

/// How the connection is secured, from `sslmode` in the URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SslChoice {
    /// `sslmode=disable`: plaintext.
    Disable,
    /// `sslmode=require`: encrypted, server certificate not verified.
    Require,
    /// `sslmode=verify-full`: encrypted, certificate and host name verified.
    VerifyFull,
}

/// Parses the URL. `sslmode` must be present and one of `disable`, `require`
/// or `verify-full`. tokio-postgres only knows the first two, so `verify-full`
/// is rewritten to `require` for parsing, and the real check happens in our TLS config.
pub fn parse_url(url: &str) -> Result<(Config, SslChoice)> {
    let (rewritten, choice) = match split_sslmode(url)? {
        Some(found) => found,
        None => (url.to_owned(), implicit_choice(url)?),
    };
    let mut config: Config = rewritten
        .parse()
        .map_err(|_| Error::Database("invalid database URL".into()))?;
    config.ssl_mode(match choice {
        SslChoice::Disable => SslMode::Disable,
        SslChoice::Require | SslChoice::VerifyFull => SslMode::Require,
    });
    if config.get_connect_timeout().is_none() {
        config.connect_timeout(CONNECT_TIMEOUT);
    }
    Ok((config, choice))
}

/// Without `sslmode`, a local socket or a loopback host means `disable`. Any other
/// host needs an explicit `sslmode`.
fn implicit_choice(url: &str) -> Result<SslChoice> {
    let host = connection_host(url);
    let local = match host.as_deref() {
        None => true,
        Some(h) => {
            h.starts_with('/')
                || h.eq_ignore_ascii_case("localhost")
                || h.starts_with("127.")
                || h == "::1"
                || h == "[::1]"
        }
    };
    if local {
        Ok(SslChoice::Disable)
    } else {
        Err(Error::Database(
            "the database URL has no sslmode and its host is not a local socket or loopback address; \
             set sslmode=disable, sslmode=require or sslmode=verify-full explicitly"
                .into(),
        ))
    }
}

/// The host a URL or keyword string connects to: an explicit `host=` (query or
/// keyword) wins over the URL authority. `None` when no host is given at all.
fn connection_host(url: &str) -> Option<String> {
    let query_host = url
        .split(['?', '&', ' '])
        .find_map(|part| part.strip_prefix("host="))
        .or_else(|| {
            url.split_whitespace()
                .find_map(|part| part.strip_prefix("host="))
        })
        .map(str::to_owned);
    if let Some(host) = query_host {
        return Some(host);
    }
    let rest = url
        .strip_prefix("postgres://")
        .or_else(|| url.strip_prefix("postgresql://"))?;
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(bracketed) = hostport.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("").to_owned()
    } else {
        hostport.split(':').next().unwrap_or("").to_owned()
    };
    Some(host)
}

/// Finds the first `sslmode=` in a URL (after `?`, `&` or whitespace, or at the start)
/// and returns the URL with its value replaced by a value tokio-postgres accepts.
/// `None` when the URL has no `sslmode`.
fn split_sslmode(url: &str) -> Result<Option<(String, SslChoice)>> {
    const KEY: &str = "sslmode=";
    let bad = |v: &str| {
        Error::Database(format!(
            "unsupported sslmode {v:?}; use sslmode=disable, sslmode=require or sslmode=verify-full"
        ))
    };
    let Some(start) = url.match_indices(KEY).map(|(i, _)| i).find(|&i| {
        url[..i]
            .chars()
            .next_back()
            .is_none_or(|c| matches!(c, '?' | '&') || c.is_whitespace())
    }) else {
        return Ok(None);
    };
    let value_start = start + KEY.len();
    let value_len = url[value_start..]
        .find(|c: char| c == '&' || c.is_whitespace())
        .unwrap_or(url.len() - value_start);
    let value = &url[value_start..value_start + value_len];
    let (replacement, choice) = match value {
        "disable" => ("disable", SslChoice::Disable),
        "require" => ("require", SslChoice::Require),
        "verify-full" => ("require", SslChoice::VerifyFull),
        other => return Err(bad(other)),
    };
    let rewritten = format!(
        "{}{}{}",
        &url[..value_start],
        replacement,
        &url[value_start + value_len..]
    );
    Ok(Some((rewritten, choice)))
}

/// TLS configuration for a database connection. `None` for `disable`.
///
/// `require` encrypts without checking the server certificate or host name, so
/// the caller prints a warning. `verify-full` uses `pg_ca_file` or the system roots.
pub async fn tls_for(
    choice: SslChoice,
    pg_ca_file: Option<&Path>,
) -> Result<Option<Arc<rustls::ClientConfig>>> {
    if choice == SslChoice::Disable {
        return Ok(None);
    }
    let ca = pg_ca_file.map(Path::to_path_buf);
    tokio::task::spawn_blocking(move || build_tls(choice, ca.as_deref()))
        .await
        .map_err(|_| Error::Database("TLS setup panicked".into()))?
        .map(Some)
}

fn build_tls(choice: SslChoice, ca: Option<&Path>) -> Result<Arc<rustls::ClientConfig>> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Database(format!("TLS setup: {e}")))?;
    let cfg = match choice {
        SslChoice::Disable => {
            return Err(Error::Database("TLS requested for sslmode=disable".into()));
        }
        SslChoice::Require => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertificateCheck { provider }))
            .with_no_client_auth(),
        SslChoice::VerifyFull => {
            let mut roots = RootCertStore::empty();
            match ca {
                Some(path) => {
                    let pem = std::fs::read(path).map_err(|e| {
                        Error::Database(format!("cannot read {}: {}", path.display(), e.kind()))
                    })?;
                    let certs = <rustls::pki_types::CertificateDer<'_> as rustls::pki_types::pem::PemObject>::pem_slice_iter(&pem)
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(|_| Error::Database(format!("{} is not a PEM certificate file", path.display())))?;
                    let (added, _) = roots.add_parsable_certificates(certs);
                    if added == 0 {
                        return Err(Error::Database(format!(
                            "{} holds no certificates",
                            path.display()
                        )));
                    }
                }
                None => {
                    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
                    if roots.is_empty() {
                        return Err(Error::Database(
                            "sslmode=verify-full found no system roots; pass --pg-ca-file".into(),
                        ));
                    }
                }
            }
            builder.with_root_certificates(roots).with_no_client_auth()
        }
    };
    Ok(Arc::new(cfg))
}

/// Accepts any server certificate. Handshake signatures are still checked.
#[derive(Debug)]
struct NoCertificateCheck {
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl rustls::client::danger::ServerCertVerifier for NoCertificateCheck {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> std::result::Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Opens a connection with the given security. The connection task runs in the
/// background and ends when the client drops.
pub async fn connect(
    config: &Config,
    choice: SslChoice,
    tls: Option<Arc<rustls::ClientConfig>>,
) -> Result<Client> {
    if choice == SslChoice::Disable {
        let (client, connection) = config.connect(NoTls).await.map_err(db)?;
        spawn_connection(connection);
        return Ok(client);
    }
    let cfg = tls.ok_or_else(|| Error::Database("TLS configuration missing".into()))?;
    let connector = tokio_postgres_rustls::MakeRustlsConnect::new((*cfg).clone());
    let (client, connection) = config.connect(connector).await.map_err(db)?;
    spawn_connection(connection);
    Ok(client)
}

fn spawn_connection<S, T>(connection: Connection<S, T>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        // The client reports a closed connection on its next call; nothing else to do here.
        let _ = connection.await;
    });
}

/// Qualified table of an operation.
pub fn table_name(entry: &OpEntry) -> String {
    qualified(entry.meta.table)
}

/// View format marker: the FNV hash of the view SQL plus the format version.
fn view_marker(sql: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in sql.as_bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("v{VIEW_FORMAT}-{hash:016x}")
}

/// The `<table>_current` view for an operation table. It exposes the operation's
/// columns and the scope's finish time as `scope_finished_at`.
fn current_view_sql(entry: &OpEntry) -> String {
    let table = entry.meta.table;
    format!(
        "SELECT t.*, s.finished_at AS scope_finished_at FROM {} t JOIN {} s \
         ON s.table_name = {} AND s.region = t.region AND s.sweep_id = t.sweep_id",
        qualified(table),
        qualified("scope_state"),
        literal(table)
    )
}

/// Takes the sweep lock on the writer's session, which lives for the whole sweep.
/// Call it before [`setup`]. A second sweep fails at once rather than waiting.
pub async fn lock_sweep(writer: &Client) -> Result<()> {
    let locked: bool = writer
        .query_one("SELECT pg_try_advisory_lock($1)", &[&SWEEP_LOCK])
        .await
        .map_err(db)?
        .get(0);
    if locked {
        Ok(())
    } else {
        Err(Error::Database(
            "another fastsweep is running against this database (advisory lock held)".into(),
        ))
    }
}

/// Creates or updates the schema, marks stale `running` sweeps `abandoned`, and
/// inserts this sweep's row. Returns its id. The caller holds the sweep lock
/// ([`lock_sweep`]).
pub async fn setup(control: &Client, ops: &[&'static OpEntry]) -> Result<i64> {
    control
        .batch_execute(&format!("SET lock_timeout = {}", literal(DDL_LOCK_TIMEOUT)))
        .await
        .map_err(db)?;
    control
        .batch_execute("CREATE SCHEMA IF NOT EXISTS fastsweep")
        .await
        .map_err(db)?;
    for ddl in [SWEEPS_DDL, OUTCOMES_DDL, SCOPE_STATE_DDL, SCOPE_HISTORY_DDL] {
        control.batch_execute(ddl).await.map_err(db)?;
    }
    control
        .batch_execute(
            "CREATE INDEX IF NOT EXISTS outcomes_sweep ON fastsweep.outcomes (sweep_id);\
             CREATE INDEX IF NOT EXISTS scope_history_sweep ON fastsweep.scope_history (sweep_id)",
        )
        .await
        .map_err(db)?;
    control
        .batch_execute(
            "UPDATE fastsweep.sweeps SET status = 'abandoned', finished_at = now() WHERE status = 'running'",
        )
        .await
        .map_err(db)?;
    for entry in ops {
        let table = table_name(entry);
        control
            .batch_execute(&(entry.create_table)(&table))
            .await
            .map_err(db)?;
        let index = format!(
            "CREATE INDEX IF NOT EXISTS {} ON {table} (region, sweep_id)",
            qident(&format!("{}_rs", entry.meta.table))
        );
        control.batch_execute(&index).await.map_err(db)?;
        ensure_view(control, entry).await?;
    }
    let row = control
        .query_one(
            "INSERT INTO fastsweep.sweeps (status) VALUES ('running') RETURNING id",
            &[],
        )
        .await
        .map_err(db)?;
    row.try_get::<_, i64>(0).map_err(db)
}

/// Creates or replaces `<table>_current` when its definition marker differs.
async fn ensure_view(control: &Client, entry: &OpEntry) -> Result<()> {
    let sql = current_view_sql(entry);
    // The marker covers the view text and the table's column list, so either change recreates the view.
    let marker = view_marker(&format!(
        "{sql}\n{}",
        (entry.create_table)(&table_name(entry))
    ));
    let view_ref = qualified(&format!("{}_current", entry.meta.table));
    let current: Option<String> = control
        .query_one(
            "SELECT obj_description(to_regclass($1), 'pg_class')",
            &[&format!("{SCHEMA}.\"{}_current\"", entry.meta.table)],
        )
        .await
        .map_err(db)?
        .get(0);
    if current.as_deref() == Some(marker.as_str()) {
        return Ok(());
    }
    control
        .batch_execute(&format!(
            "DROP VIEW IF EXISTS {view_ref}; CREATE VIEW {view_ref} AS {sql}; COMMENT ON VIEW {view_ref} IS {}",
            literal(&marker)
        ))
        .await
        .map_err(db)
}

/// Opens the transaction that every COPY of the sweep runs in.
pub async fn begin(writer: &Client) -> Result<()> {
    writer.batch_execute("BEGIN").await.map_err(db)
}

/// Payload for one COPY. `Buf` over a shared vector, so the writer can take the
/// vector back when the COPY has been written.
pub struct SharedBuf {
    data: Arc<Vec<u8>>,
    pos: usize,
}

impl Buf for SharedBuf {
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn chunk(&self) -> &[u8] {
        self.data.get(self.pos..).unwrap_or(&[])
    }

    fn advance(&mut self, cnt: usize) {
        self.pos = self.pos.saturating_add(cnt).min(self.data.len());
    }
}

/// Writer task: one binary COPY per batch, in the open transaction. The client is
/// shared so the caller can still roll back after the writer ends. The receiver
/// is dropped on error, so chains fail their next send instead of waiting. A
/// batch's buffer goes back to `pool` after its COPY completes.
pub async fn write(
    client: Arc<Client>,
    mut rx: mpsc::Receiver<Batch>,
    pool: Arc<BufferPool>,
) -> Result<u64> {
    let mut batches = 0_u64;
    while let Some(batch) = rx.recv().await {
        write_batch(&client, batch, &pool).await?;
        batches += 1;
    }
    Ok(batches)
}

async fn write_batch(client: &Client, batch: Batch, pool: &BufferPool) -> Result<()> {
    let table = table_name(batch.entry);
    let statement = (batch.entry.copy_statement)(&table);
    // SET LOCAL lasts until the transaction ends, so it is reset after this COPY.
    client
        .batch_execute(&format!(
            "SET LOCAL statement_timeout = {}",
            literal(COPY_STATEMENT_TIMEOUT)
        ))
        .await
        .map_err(db)?;
    let sink = client
        .copy_in::<_, SharedBuf>(statement.as_str())
        .await
        .map_err(db)?;
    let mut sink = std::pin::pin!(sink);
    let data = Arc::new(batch.bytes);
    sink.send(SharedBuf {
        data: Arc::clone(&data),
        pos: 0,
    })
    .await
    .map_err(db)?;
    sink.send(SharedBuf {
        data: Arc::new(TRAILER.to_vec()),
        pos: 0,
    })
    .await
    .map_err(db)?;
    let stored = sink.as_mut().finish().await.map_err(db)?;
    client
        .batch_execute("SET LOCAL statement_timeout = 0")
        .await
        .map_err(db)?;
    if stored != batch.rows {
        return Err(Error::Database(format!(
            "COPY into {table} stored {stored} rows, expected {}",
            batch.rows
        )));
    }
    // The copy is finished, so the payload's last reference is gone; reuse its buffer.
    if let Some(buf) = Arc::into_inner(data) {
        pool.give(buf);
    }
    Ok(())
}

/// What the final transaction writes.
pub struct Finish<'a> {
    pub sweep_id: i64,
    /// `complete` or `partial`.
    pub status: &'static str,
    pub account: Option<&'a str>,
    pub regions: &'a [String],
    pub resources: i64,
    pub requests: i64,
    pub retries: i64,
    pub wall_ms: i64,
    pub report: serde_json::Value,
    /// Every chain result. Only recorded ones reach the outcomes table and scope state.
    pub outcomes: &'a [ChainResult],
    /// Complete sweeps to keep per scope.
    pub keep: i64,
}

/// Commit-time work inside the open transaction:
///
/// 1. Rows this sweep wrote for chains that were not OK are deleted, so they never become current.
/// 2. Each OK chain makes its scope point at this sweep (`scope_state`, `scope_history`).
/// 3. Outcomes and the sweep row are written, in one statement each.
/// 4. Retention keeps the last `keep` OK sweeps per scope and prunes older rows.
///
/// The caller commits.
pub async fn finalize(writer: &Client, f: &Finish<'_>) -> Result<()> {
    let recorded: Vec<&ChainResult> = f.outcomes.iter().filter(|o| o.record).collect();
    for chain in recorded.iter().filter(|o| o.status != Status::Ok) {
        writer
            .execute(
                &format!(
                    "DELETE FROM {} WHERE region = $1 AND sweep_id = $2",
                    table_name(chain.entry)
                ),
                &[&chain.region, &f.sweep_id],
            )
            .await
            .map_err(db)?;
    }
    let mut tables = Vec::new();
    let mut regions = Vec::new();
    let mut rows = Vec::new();
    for chain in recorded.iter().filter(|o| o.status == Status::Ok) {
        tables.push(chain.entry.meta.table.to_owned());
        regions.push(chain.region.clone());
        rows.push(i64::try_from(chain.rows).unwrap_or(i64::MAX));
    }
    if !tables.is_empty() {
        writer
            .execute(
                "INSERT INTO fastsweep.scope_state (table_name, region, sweep_id, finished_at, rows) \
                 SELECT d.t, d.r, $1, now(), d.n FROM unnest($2::text[], $3::text[], $4::int8[]) AS d(t, r, n) \
                 ON CONFLICT (table_name, region) DO UPDATE SET sweep_id = EXCLUDED.sweep_id, \
                 finished_at = EXCLUDED.finished_at, rows = EXCLUDED.rows",
                &[&f.sweep_id, &tables, &regions, &rows],
            )
            .await
            .map_err(db)?;
        writer
            .execute(
                "INSERT INTO fastsweep.scope_history (table_name, region, sweep_id) \
                 SELECT d.t, d.r, $1 FROM unnest($2::text[], $3::text[]) AS d(t, r) \
                 ON CONFLICT DO NOTHING",
                &[&f.sweep_id, &tables, &regions],
            )
            .await
            .map_err(db)?;
    }
    insert_outcomes(writer, f.sweep_id, &recorded).await?;
    writer
        .execute(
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
    prune(writer, f.sweep_id, f.keep).await
}

/// One multi-row insert: each column is a parallel array, one element per chain.
async fn insert_outcomes(writer: &Client, sweep_id: i64, chains: &[&ChainResult]) -> Result<()> {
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
    let ms: Vec<i64> = chains
        .iter()
        .map(|c| i64::try_from(c.elapsed().as_millis()).unwrap_or(i64::MAX))
        .collect();
    writer
        .execute(
            "INSERT INTO fastsweep.outcomes (sweep_id, service, operation, region, status, error_code, \
             pages, rows, bytes, retries, ms) \
             SELECT $1, d.svc, d.op, d.reg, d.st, d.code, d.pg, d.rw, d.by, d.re, d.ms \
             FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::int4[], \
             $8::int8[], $9::int8[], $10::int4[], $11::int8[]) \
             AS d(svc, op, reg, st, code, pg, rw, by, re, ms)",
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
            ],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// Retention. Scope history keeps the newest `keep` OK sweeps per scope; older rows
/// of those sweeps are deleted. Then outcome and sweep rows are deleted when no
/// scope history row references their sweep, except the current sweep. The sweep
/// log therefore lasts exactly as long as some scope's data still points at it.
async fn prune(writer: &Client, current: i64, keep: i64) -> Result<()> {
    let stale = writer
        .query(
            "WITH ranked AS (SELECT table_name, region, sweep_id, \
             row_number() OVER (PARTITION BY table_name, region ORDER BY sweep_id DESC) AS rn \
             FROM fastsweep.scope_history) \
             SELECT table_name, region, sweep_id FROM ranked WHERE rn > $1",
            &[&keep],
        )
        .await
        .map_err(db)?;
    let mut by_table: std::collections::BTreeMap<String, (Vec<String>, Vec<i64>)> =
        Default::default();
    let mut history: (Vec<String>, Vec<String>, Vec<i64>) = (Vec::new(), Vec::new(), Vec::new());
    for row in &stale {
        let (table, region, sweep): (String, String, i64) = (row.get(0), row.get(1), row.get(2));
        let entry = by_table.entry(table.clone()).or_default();
        entry.0.push(region.clone());
        entry.1.push(sweep);
        history.0.push(table);
        history.1.push(region);
        history.2.push(sweep);
    }
    for (table, (regions, sweeps)) in &by_table {
        writer
            .execute(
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
    if !history.0.is_empty() {
        writer
            .execute(
                "DELETE FROM fastsweep.scope_history h USING unnest($1::text[], $2::text[], $3::int8[]) AS d(t, r, s) \
                 WHERE h.table_name = d.t AND h.region = d.r AND h.sweep_id = d.s",
                &[&history.0, &history.1, &history.2],
            )
            .await
            .map_err(db)?;
    }
    writer
        .execute(
            "DELETE FROM fastsweep.outcomes o WHERE o.sweep_id <> $1 \
             AND NOT EXISTS (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = o.sweep_id)",
            &[&current],
        )
        .await
        .map_err(db)?;
    writer
        .execute(
            "DELETE FROM fastsweep.sweeps s WHERE s.id <> $1 \
             AND NOT EXISTS (SELECT 1 FROM fastsweep.scope_history h WHERE h.sweep_id = s.id)",
            &[&current],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// Rolls back the open transaction. A failed ROLLBACK is logged: the sweep is
/// already failing, and the connection closing aborts the transaction anyway.
pub async fn rollback(writer: &Client) {
    if let Err(e) = writer.batch_execute("ROLLBACK").await {
        eprintln!("fastsweep: rollback failed: {e}");
    }
}

/// Marks a sweep failed on the control connection, outside any transaction.
pub async fn mark_failed(control: &Client, sweep_id: i64, message: &str) -> Result<()> {
    let report = serde_json::json!({ "error": message });
    control
        .execute(
            "UPDATE fastsweep.sweeps SET status = 'failed', finished_at = now(), report = $2 WHERE id = $1",
            &[&sweep_id, &report],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// Commits the open transaction.
pub async fn commit(writer: &Client) -> Result<()> {
    writer.batch_execute("COMMIT").await.map_err(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sslmode_is_required_and_mapped() {
        let (_, c) = split_sslmode("postgres://u@h/db?sslmode=disable")
            .unwrap()
            .unwrap();
        assert_eq!(c, SslChoice::Disable);
        let (rewritten, c) = split_sslmode(
            "postgres://u@h/db?application_name=x&sslmode=verify-full&connect_timeout=5",
        )
        .unwrap()
        .unwrap();
        assert_eq!(c, SslChoice::VerifyFull);
        assert_eq!(
            rewritten,
            "postgres://u@h/db?application_name=x&sslmode=require&connect_timeout=5"
        );
        let (_, c) = split_sslmode("host=/tmp user=u sslmode=require")
            .unwrap()
            .unwrap();
        assert_eq!(c, SslChoice::Require);
        let err = split_sslmode("postgres://u@h/db?sslmode=prefer")
            .err()
            .unwrap();
        assert!(err.to_string().contains("prefer"), "{err}");
    }

    #[test]
    fn a_missing_sslmode_is_disable_only_for_local_hosts() {
        assert_eq!(
            implicit_choice("postgres://u@localhost/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@127.0.0.1:5432/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@[::1]/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@/db?host=/var/run/postgresql").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("host=/tmp user=u").unwrap(),
            SslChoice::Disable
        );
        let remote = implicit_choice("postgres://u@db.example.com/db")
            .err()
            .unwrap();
        assert!(remote.to_string().contains("sslmode"), "{remote}");
        assert!(parse_url("postgres://u@db.example.com/db").is_err());
        let (_, choice) = parse_url("postgres://u@localhost/db").unwrap();
        assert_eq!(choice, SslChoice::Disable);
    }

    #[test]
    fn identifiers_and_literals_are_quoted() {
        assert_eq!(qident("a\"b"), "\"a\"\"b\"");
        assert_eq!(literal("it's"), "'it''s'");
        assert_eq!(
            qualified("iam_list_users"),
            "\"fastsweep\".\"iam_list_users\""
        );
    }

    #[test]
    fn view_marker_changes_with_the_definition() {
        assert_ne!(view_marker("SELECT 1"), view_marker("SELECT 2"));
        assert_eq!(view_marker("SELECT 1"), view_marker("SELECT 1"));
    }

    #[test]
    fn shared_buf_yields_its_bytes_once() {
        let mut buf = SharedBuf {
            data: Arc::new(vec![1, 2, 3, 4]),
            pos: 0,
        };
        assert_eq!(buf.remaining(), 4);
        assert_eq!(buf.chunk(), &[1, 2, 3, 4]);
        buf.advance(3);
        assert_eq!(buf.chunk(), &[4]);
        buf.advance(10);
        assert_eq!(buf.remaining(), 0);
    }

    use fastpath::copy::{CopyBuf, row_prefix};

    const ECR_PAGE: &str = r#"{"repositories":[{"repositoryName":"a","repositoryArn":"arn:x","createdAt":1700000000.5},{"repositoryName":"b\"q","createdAt":1700000001},{"repositoryName":"c"}]}"#;
    const TABLE: &str = "ecr_describe_repositories";

    fn ecr() -> &'static OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| {
                e.meta.operation == "DescribeRepositories"
                    && e.meta.service_endpoint_prefix == "api.ecr"
            })
            .expect("ecr DescribeRepositories")
    }

    /// Decodes `page` with the generated decoder, as a chain does.
    fn batch_for(sweep_id: i64, region: &str, page: &str) -> Batch {
        let entry = ecr();
        let mut buf = CopyBuf::with_capacity(1024);
        let mut token = Vec::new();
        let prefix = row_prefix(sweep_id, region);
        (entry.decode_page)(page.as_bytes(), &mut buf, &mut token, &prefix).expect("decode page");
        Batch {
            entry,
            bytes: buf.buf,
            rows: buf.rows,
            budget: None,
        }
    }

    fn chain(region: &str, status: Status) -> ChainResult {
        ChainResult {
            entry: ecr(),
            region: region.to_owned(),
            record: true,
            status,
            error_code: (status != Status::Ok).then(|| "AccessDenied".to_owned()),
            requests: 1,
            pages: 1,
            rows: 3,
            bytes: 100,
            retries: 0,
            start: Duration::ZERO,
            end: Duration::from_millis(7),
            captured: Vec::new(),
        }
    }

    /// One sweep: each `(region, status)` writes its page, then finalizes.
    /// Returns the sweep id. The writer's session (and its lock) is dropped.
    async fn sweep_with(url: &str, keep: i64, plan: &[(&str, Status)]) -> i64 {
        let (cfg, choice) = parse_url(url).expect("url");
        let tls = tls_for(choice, None).await.expect("tls");
        let writer = Arc::new(connect(&cfg, choice, tls.clone()).await.expect("writer"));
        lock_sweep(&writer).await.expect("lock");
        let control = connect(&cfg, choice, tls).await.expect("control");
        let sweep_id = setup(&control, fastpath::ops::ALL).await.expect("setup");
        begin(&writer).await.expect("begin");
        let pool = Arc::new(BufferPool::default());
        let (tx, rx) = mpsc::channel(8);
        for (region, _) in plan {
            tx.send(batch_for(sweep_id, region, ECR_PAGE))
                .await
                .expect("send");
        }
        drop(tx);
        write(writer.clone(), rx, pool).await.expect("write");
        let outcomes: Vec<ChainResult> = plan.iter().map(|(r, st)| chain(r, *st)).collect();
        let regions: Vec<String> = plan
            .iter()
            .filter(|(_, st)| *st == Status::Ok)
            .map(|(r, _)| (*r).to_owned())
            .collect();
        let status = if plan.iter().all(|(_, st)| *st == Status::Ok) {
            "complete"
        } else {
            "partial"
        };
        let finish = Finish {
            sweep_id,
            status,
            account: Some("123456789012"),
            regions: &regions,
            resources: 0,
            requests: 1,
            retries: 0,
            wall_ms: 5,
            report: serde_json::json!({ "sweep": sweep_id }),
            outcomes: &outcomes,
            keep,
        };
        finalize(&writer, &finish).await.expect("finalize");
        commit(&writer).await.expect("commit");
        sweep_id
    }

    async fn count(client: &Client, sql: &str) -> i64 {
        client.query_one(sql, &[]).await.expect("count").get(0)
    }

    /// Needs a scratch PostgreSQL database; its `fastsweep` schema is dropped first.
    /// Example: `FASTSWEEP_TEST_DATABASE_URL='postgres://u@localhost/scratch?sslmode=disable' \
    /// cargo test -p sweep -- --ignored scope_currency`
    #[tokio::test]
    #[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
    async fn scope_currency_follows_each_region_and_never_keeps_incomplete_rows() {
        let url =
            std::env::var("FASTSWEEP_TEST_DATABASE_URL").expect("set FASTSWEEP_TEST_DATABASE_URL");
        let (cfg, choice) = parse_url(&url).expect("url");
        let tls = tls_for(choice, None).await.expect("tls");
        let reset = connect(&cfg, choice, tls.clone()).await.expect("connect");
        reset
            .batch_execute("DROP SCHEMA IF EXISTS fastsweep CASCADE")
            .await
            .expect("reset");
        drop(reset);

        // A second sweep cannot start while the first holds the lock. The first's row
        // stays `running` until the next sweep that starts marks it abandoned.
        let held = connect(&cfg, choice, tls.clone()).await.expect("held");
        lock_sweep(&held).await.expect("first lock");
        let held_control = connect(&cfg, choice, tls.clone())
            .await
            .expect("held control");
        let stale = setup(&held_control, fastpath::ops::ALL)
            .await
            .expect("first setup");
        let other = connect(&cfg, choice, tls.clone()).await.expect("other");
        let err = lock_sweep(&other).await.expect_err("lock is held");
        assert!(err.to_string().contains("another fastsweep"), "{err}");
        drop(held);
        drop(held_control);
        drop(other);

        // Sweep 1 completes both regions.
        let s1 = sweep_with(
            &url,
            2,
            &[("us-east-1", Status::Ok), ("eu-west-1", Status::Ok)],
        )
        .await;
        let check = connect(&cfg, choice, tls.clone()).await.expect("check");
        // The stale row is no longer `running`: abandoned, then pruned as older than the kept sweeps.
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.sweeps WHERE id = {stale} AND status = 'running'")).await,
            0
        );
        assert_eq!(
            count(
                &check,
                &format!("SELECT count(*) FROM fastsweep.{TABLE}_current")
            )
            .await,
            6
        );

        // Sweep 2: us-east-1 is denied after writing a partial page, eu-west-1 completes.
        // Us keeps sweep 1's rows; the partial rows are deleted before commit.
        let s2 = sweep_with(
            &url,
            2,
            &[("us-east-1", Status::Error), ("eu-west-1", Status::Ok)],
        )
        .await;
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE region = 'us-east-1' AND sweep_id = {s2}")).await,
            0
        );
        assert_eq!(
            count(&check, &format!("SELECT sweep_id FROM fastsweep.scope_state WHERE table_name = '{TABLE}' AND region = 'us-east-1'")).await,
            s1
        );
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'us-east-1' AND sweep_id = {s1}")).await,
            3
        );
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'eu-west-1' AND sweep_id = {s2}")).await,
            3
        );

        // Sweep 3 with --keep 1 completes us-east-1 only (eu-west-1 is skipped and keeps sweep 2).
        // Retention then drops each scope's older sweeps.
        let s3 = sweep_with(&url, 1, &[("us-east-1", Status::Ok)]).await;
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'us-east-1' AND sweep_id = {s3}")).await,
            3
        );
        assert_eq!(
            count(
                &check,
                &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {s1}")
            )
            .await,
            0,
            "sweep 1 rows are older than the last kept sweep of both scopes"
        );
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'eu-west-1' AND sweep_id = {s2}")).await,
            3
        );

        // A writer failure rolls back, and the sweep row becomes `failed`.
        let writer = Arc::new(connect(&cfg, choice, tls.clone()).await.expect("writer"));
        lock_sweep(&writer).await.expect("lock");
        let failing = setup(&check, fastpath::ops::ALL).await.expect("setup");
        begin(&writer).await.expect("begin");
        let pool = Arc::new(BufferPool::default());
        let (tx, rx) = mpsc::channel(4);
        let mut bad = batch_for(failing, "us-east-1", ECR_PAGE);
        bad.rows = 99;
        tx.send(bad).await.expect("send");
        drop(tx);
        let err = write(writer.clone(), rx, pool)
            .await
            .expect_err("row count mismatch");
        assert!(err.to_string().contains("expected 99"), "{err}");
        rollback(&writer).await;
        mark_failed(&check, failing, &err.to_string())
            .await
            .expect("mark failed");
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.sweeps WHERE id = {failing} AND status = 'failed'")).await,
            1
        );
        assert_eq!(
            count(
                &check,
                &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {failing}")
            )
            .await,
            0
        );
        assert_eq!(
            count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'us-east-1' AND sweep_id = {s3}")).await,
            3
        );
    }

    /// A COPY that fails mid-transaction (the batch's field count is wrong) rolls back
    /// everything the transaction already wrote, and the sweep is `failed`.
    #[tokio::test]
    #[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
    async fn a_failing_copy_rolls_the_whole_transaction_back() {
        let url =
            std::env::var("FASTSWEEP_TEST_DATABASE_URL").expect("set FASTSWEEP_TEST_DATABASE_URL");
        let (cfg, choice) = parse_url(&url).expect("url");
        let tls = tls_for(choice, None).await.expect("tls");
        let reset = connect(&cfg, choice, tls.clone()).await.expect("connect");
        reset
            .batch_execute("DROP SCHEMA IF EXISTS fastsweep CASCADE")
            .await
            .expect("reset");
        drop(reset);

        let writer = Arc::new(connect(&cfg, choice, tls.clone()).await.expect("writer"));
        lock_sweep(&writer).await.expect("lock");
        let control = connect(&cfg, choice, tls.clone()).await.expect("control");
        let sweep_id = setup(&control, fastpath::ops::ALL).await.expect("setup");
        begin(&writer).await.expect("begin");
        let pool = Arc::new(BufferPool::default());
        let (tx, rx) = mpsc::channel(4);
        tx.send(batch_for(sweep_id, "us-east-1", ECR_PAGE))
            .await
            .expect("send");
        // A tuple with one field where the table has many: the server rejects the COPY.
        let mut bad = Vec::from(fastpath::copy::HEADER);
        bad.extend_from_slice(&1_i16.to_be_bytes());
        bad.extend_from_slice(&(-1_i32).to_be_bytes());
        tx.send(Batch {
            entry: ecr(),
            bytes: bad,
            rows: 1,
            budget: None,
        })
        .await
        .expect("send");
        drop(tx);
        let err = write(writer.clone(), rx, pool)
            .await
            .expect_err("the bad COPY must fail");
        rollback(&writer).await;
        mark_failed(&control, sweep_id, &err.to_string())
            .await
            .expect("mark");
        assert_eq!(
            count(
                &control,
                &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {sweep_id}")
            )
            .await,
            0,
            "the page written before the bad COPY is rolled back too"
        );
        assert_eq!(
            count(&control, &format!("SELECT count(*) FROM fastsweep.sweeps WHERE id = {sweep_id} AND status = 'failed'")).await,
            1
        );
    }

    #[test]
    fn identifiers_in_generated_sql_are_quoted_once() {
        let sql = current_view_sql(ecr());
        assert!(
            sql.contains("\"fastsweep\".\"ecr_describe_repositories\""),
            "{sql}"
        );
        assert!(
            sql.contains("s.table_name = 'ecr_describe_repositories'"),
            "{sql}"
        );
    }
}
