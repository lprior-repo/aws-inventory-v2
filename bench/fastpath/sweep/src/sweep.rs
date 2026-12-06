//! One sweep from start to commit.
//!
//! Timeline. The database is opened (connect, sweep lock, sweep id reserved) at the same
//! time as credentials and TLS roots are loaded. Once those are ready, the chains start,
//! and the schema setup and the writers run beside them. Writers wait for setup and
//! buffer nothing themselves: chains fill the bounded channel until they start.
//!
//! A sweep is `complete` when every scope finished OK (or its service is unavailable),
//! and `partial` otherwise (including the deadline). A fatal error is `failed`, and its
//! rows are deleted where possible. Rows of chains that did not finish OK never become
//! current: see `pg::finalize`.

use crate::chain::{Batch, BufferPool, CredentialSource, DnsCache, Live, Shared, Stop};
use crate::config::Config;
use crate::creds;
use crate::lane::Lanes;
use crate::pg::writer::{self, Queue, Setup};
use crate::pg::{self, Finish, SslChoice, Writers};
use crate::pool::ConnPool;
use crate::report::{self, Header, Report, Timeline};
use crate::schedule::{self, Selection};
use crate::verify::VerifierBudget;
use crate::{Error, Result};
use rustls::RootCertStore;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use std::future::Future;
use std::io::Read;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;
use tokio_postgres::Client;

/// Batches queued for the writers. Chains wait when it is full.
const CHANNEL_CAPACITY: usize = 64;
const MAX_CA_FILE: u64 = 1 << 20;
/// Time allowed after the deadline for the final COMMIT and cleanup. Past this,
/// the sweep is abandoned and its connections close, which rolls the transaction back.
const GRACE: Duration = Duration::from_secs(30);

/// Bound on each step of failing a sweep, so a stuck writer cannot hang the exit.
const FAIL_STEP: Duration = Duration::from_secs(5);

/// Runs one sweep and returns its report.
pub async fn run(cfg: Config) -> Result<Report> {
    let t0 = Instant::now();
    let (stop_tx, stop_rx) = watch::channel(Stop::Run);
    // The deadline covers the whole run, credentials included.
    let deadline = tokio::time::Instant::from_std(t0 + cfg.deadline);
    let timer = tokio::spawn({
        let stop = stop_tx.clone();
        async move {
            tokio::time::sleep_until(deadline).await;
            let _ = stop.send(Stop::Deadline);
        }
    });
    // The database handle lives outside the bounded future, so a sweep that overruns
    // its grace period can still be marked failed.
    let mut slot: Option<Db> = None;
    let limit = deadline + GRACE;
    let result =
        match tokio::time::timeout_at(limit, sweep(&cfg, t0, &stop_tx, stop_rx, &mut slot)).await {
            Ok(result) => result,
            Err(_) => Err(Error::Sweep(
                "the sweep did not finish within the deadline plus its grace period".into(),
            )),
        };
    if let Err(error) = &result {
        // Anything still running stops now and releases its writer sender.
        let _ = stop_tx.send(Stop::Aborted);
        if let Some(report) = fail_slot(&mut slot, error).await {
            timer.abort();
            return Ok(report);
        }
    }
    timer.abort();
    result
}

/// Rolls back and marks the sweep failed, if the sweep has a database.
async fn fail_slot(slot: &mut Option<Db>, error: &Error) -> Option<Report> {
    if let Some(db) = slot.as_mut() {
        if let Some(report) = db.published_report.clone() {
            return Some(report);
        }
        db.fail(error).await;
    }
    None
}

/// The control connection of one sweep, which holds its lock, and the sweep's id.
struct Db {
    control: Arc<Client>,
    sweep_id: i64,
    /// How writer connections are opened.
    writers: Writers,
    /// Schema setup, while it runs. The failure path waits for it first.
    setup: Option<JoinHandle<Result<()>>>,
    /// Writer tasks stay owned by the database until cleanup has made their COPYs inert.
    writer_tasks: Vec<JoinHandle<Result<u64>>>,
    /// Report saved immediately after publication, before optional retention work.
    published_report: Option<Report>,
}

impl Db {
    /// Connects, takes the sweep lock and reserves the sweep id. The schema is brought up
    /// to date later, by [`prepare_schema`], while collection runs.
    async fn open(url: &str, pg_ca: Option<&Path>, writers: usize) -> Result<Self> {
        let (config, choice) = pg::parse_url(url)?;
        if choice == SslChoice::Require {
            eprintln!(
                "fastsweep: warning: sslmode=require encrypts the database connection \
                 but does not verify the server certificate; use sslmode=verify-full to verify it"
            );
        }
        let tls = pg::tls_for(choice, pg_ca).await?;
        let control = pg::open_control(&config, choice, tls.clone()).await?;
        let sweep_id = pg::reserve(&control).await?;
        Ok(Self {
            control: Arc::new(control),
            sweep_id,
            writers: Writers {
                config,
                choice,
                tls,
                count: writers,
            },
            setup: None,
            writer_tasks: Vec::new(),
            published_report: None,
        })
    }

    /// Marks the sweep failed, then deletes what it wrote. All setup and writer tasks are
    /// joined before failure handling: dropping a writer handle would detach a COPY that
    /// could still commit after cleanup. The control connection remains alive until the
    /// failure transaction is done, so its advisory lock covers the whole cleanup.
    async fn fail(&mut self, error: &Error) {
        if let Some(task) = self.setup.as_mut() {
            task.abort();
            let _ = task.await;
            self.setup = None;
        }
        for task in &self.writer_tasks {
            task.abort();
        }
        let _ = join_writers(&mut self.writer_tasks).await;
        // Setup may have left a transaction open. Roll it back while retaining the
        // connection (and therefore the critical advisory lock) through cleanup.
        // A transport black hole can outlive PostgreSQL's statement timeout; bound
        // the diagnostic rollback while retaining the control connection and lock.
        let _ = tokio::time::timeout(FAIL_STEP, pg::rollback(&self.control)).await;

        let connected = tokio::time::timeout(
            FAIL_STEP,
            pg::conn::connect(
                &self.writers.config,
                self.writers.choice,
                self.writers.tls.clone(),
            ),
        )
        .await;
        let Ok(Ok(fresh)) = connected else {
            return;
        };
        let fresh = Arc::new(fresh);
        // Each writer holds a session fence until its PostgreSQL backend closes.
        // Acquiring every fence proves no COPY backend can still commit before
        // failure marking or row deletion.
        let fenced = tokio::time::timeout(FAIL_STEP * 2, async {
            for index in 0..self.writers.count {
                fresh
                    .execute(
                        "SELECT pg_advisory_lock($1)",
                        &[&pg::writer_fence_key(self.sweep_id, index)],
                    )
                    .await
                    .map_err(|_| ())?;
            }
            Ok::<(), ()>(())
        })
        .await;
        if !matches!(fenced, Ok(Ok(()))) {
            return;
        }
        // Rows are deleted only if this call marked the sweep failed. If the final commit
        // won the race, the sweep is complete and its rows stay.
        let marked = tokio::time::timeout(
            FAIL_STEP,
            pg::mark_failed(&fresh, self.sweep_id, &error.to_string()),
        )
        .await;
        if let Ok(Ok(true)) = marked {
            let _ = tokio::time::timeout(
                FAIL_STEP * 2,
                pg::delete_sweep_rows(&fresh, fastpath::ops::ALL, self.sweep_id),
            )
            .await;
        }
    }
}

/// Setup that runs beside collection. Writers start only when it reports Ready.
async fn prepare_schema(
    control: Arc<Client>,
    sweep_id: i64,
    ready: watch::Sender<Setup>,
    stop: watch::Sender<Stop>,
) -> Result<()> {
    match pg::prepare(&control, fastpath::ops::ALL, sweep_id).await {
        Ok(()) => {
            let _ = ready.send(Setup::Ready);
            Ok(())
        }
        Err(e) => {
            let _ = ready.send(Setup::Failed);
            let _ = stop.send(Stop::Aborted);
            Err(e)
        }
    }
}

/// Opens the credentials. Their refresher runs in a background thread after this returns.
async fn open_credentials(
    profile: Option<String>,
    identity: Arc<std::sync::OnceLock<String>>,
    provider_opts: creds::Options,
    verifier_opts: creds::Options,
) -> Result<(creds::CredentialsHandle, Duration)> {
    let started = Instant::now();
    let handle = tokio::task::spawn_blocking(move || {
        creds::open_bound(profile.as_deref(), provider_opts, verifier_opts, identity)
    })
    .await
    .map_err(|_| Error::Credentials("credential loading panicked".into()))??;
    Ok((handle, started.elapsed()))
}

fn credential_options(
    tls: Option<Arc<rustls::ClientConfig>>,
    over: Option<&crate::endpoints::Override>,
) -> (creds::Options, creds::Options) {
    let provider = creds::Options::default();
    let mut verifier = creds::Options {
        tls,
        ..creds::Options::default()
    };
    if let Some(over) = over {
        verifier.sts_connect_authority = Some(over.authority.clone());
        verifier.sts_override_tls = Some(over.tls);
    }
    (provider, verifier)
}

/// The chains read the refreshing handle directly. Each method is a thin pass-through.
impl CredentialSource for creds::CredentialsHandle {
    fn current(&self) -> Live {
        let now = self.snapshot();
        Live {
            generation: now.generation,
            credentials: Arc::clone(&now.credentials),
            expires_at: now.expires_at,
        }
    }

    fn report_expired(&self, generation: u64) {
        creds::CredentialsHandle::report_expired(self, generation);
    }

    fn refreshed_after(&self, seen: u64) -> Pin<Box<dyn Future<Output = bool> + Send + '_>> {
        Box::pin(async move {
            creds::CredentialsHandle::refreshed_after(self, seen)
                .await
                .is_some()
        })
    }
}

async fn load_tls(
    ca_file: Option<std::path::PathBuf>,
) -> Result<Option<Arc<rustls::ClientConfig>>> {
    tokio::task::spawn_blocking(move || tls_config(ca_file.as_deref()))
        .await
        .map_err(|_| Error::Usage("TLS setup panicked".into()))?
}

async fn open_database(cfg: &Config, slot: &mut Option<Db>) -> Result<Duration> {
    let started = Instant::now();
    if let Some(url) = &cfg.database_url {
        // Publish the reserved handle before the other startup branches complete. If
        // startup exceeds grace, run() can still fail this sweep and release its lock.
        *slot = Some(Db::open(url, cfg.pg_ca_file.as_deref(), cfg.writers).await?);
    }
    Ok(started.elapsed())
}

fn warn_if_expiring(expires_at: Option<i64>, deadline: Duration) {
    let Some(expires) = expires_at else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let left = expires.saturating_sub(now);
    if left < i64::try_from(deadline.as_secs()).unwrap_or(i64::MAX) {
        eprintln!(
            "fastsweep: warning: credentials expire in {left} seconds, before the {} second deadline; \
             chains that run after expiry fail with ExpiredCredentials",
            deadline.as_secs()
        );
    }
}

async fn sweep(
    cfg: &Config,
    t0: Instant,
    stop_tx: &watch::Sender<Stop>,
    stop_rx: watch::Receiver<Stop>,
    slot: &mut Option<Db>,
) -> Result<Report> {
    // The database reservation and collector roots open together. Credential
    // providers keep their own endpoints; the account verifier is configured after
    // collector TLS is ready.
    let (opened, tls) = tokio::join!(open_database(cfg, slot), load_tls(cfg.ca_file.clone()));
    let setup_time = opened?;
    let tls = tls?;
    let identity = Arc::new(std::sync::OnceLock::new());
    // Credential-provider STS calls keep their own default AWS endpoint and system
    // trust roots. Only the post-refresh account verifier uses the collector route.
    let (provider_opts, verifier_opts) =
        credential_options(tls.clone(), cfg.endpoint_override.as_ref());
    let (handle, credentials_time) = open_credentials(
        cfg.profile.clone(),
        identity.clone(),
        provider_opts,
        verifier_opts,
    )
    .await?;
    let first = handle.snapshot();
    warn_if_expiring(first.expires_at, cfg.deadline);
    let ops = fastpath::ops::ALL;

    let pool = Arc::new(BufferPool::default());
    let mut sink = None;
    if let Some(db) = slot.as_mut() {
        let (tx, rx) = async_channel::bounded::<Batch>(CHANNEL_CAPACITY);
        let (ready_tx, ready_rx) = watch::channel(Setup::Pending);
        let queue: Queue = rx;
        db.writer_tasks = writer::spawn(
            &db.writers,
            db.sweep_id,
            queue,
            ready_rx,
            pool.clone(),
            stop_tx.clone(),
        );
        db.setup = Some(tokio::spawn(prepare_schema(
            db.control.clone(),
            db.sweep_id,
            ready_tx,
            stop_tx.clone(),
        )));
        sink = Some(tx);
    }
    // Budget permits are KiB, so the budget bounds the memory of batches in flight.
    let budget_units = (cfg.max_buffer_bytes / 1024).max(1);
    let lanes = Arc::new(Lanes::default());
    let shared = Shared {
        lanes: lanes.clone(),
        sweep_id: slot.as_ref().map_or(0, |d| d.sweep_id),
        t0,
        creds: Arc::new(handle),
        identity,
        tls,
        over: cfg.endpoint_override.clone(),
        request_timeout: cfg.request_timeout,
        chain_budget: cfg.chain_budget,
        permits: Arc::new(Semaphore::new(cfg.max_connections)),
        stop: stop_rx,
        sink,
        budget: Arc::new(Semaphore::new(budget_units)),
        budget_units,
        pool: pool.clone(),
        conns: Arc::new(ConnPool::with_capacity(
            if cfg.reuse_connections {
                crate::pool::MAX_IDLE_PER_HOST
            } else {
                0
            },
            crate::pool::MAX_IDLE,
            cfg.max_connections,
        )),
        dns: Arc::new(DnsCache::default()),
        verifier_budget: Some(Arc::new(VerifierBudget::new(
            budget_units
                .saturating_mul(1024)
                // Include transient overlap between the collection vector and
                // the growing scope hash table, including small allocations.
                .saturating_div(8 * 256)
                .max(1),
        ))),
    };

    let selection = Selection {
        services: cfg.services.clone(),
        include_list_resources: cfg.include_list_resources,
    };
    let collection_started = Instant::now();
    // `collect` drops every batch sender, on success and on error alike, so the writers finish.
    let sharding = schedule::Sharding {
        shard_pages: cfg.shard_pages,
        shards: cfg.shards,
        name_shards: cfg.name_shards,
        reconcile_every: cfg.shard_reconcile_every,
        adaptive_name_shards: cfg.adaptive_name_shards,
        learn: slot.as_ref().map(|d| d.writers.clone()),
    };
    let collected = schedule::collect(
        shared,
        ops,
        &selection,
        cfg.regions.clone(),
        &cfg.home_region,
        sharding,
    )
    .await;
    let setup_result = match slot.as_mut().and_then(|d| d.setup.as_mut()) {
        Some(task) => {
            let result = task
                .await
                .map_err(|_| Error::Sweep("schema setup panicked".into()))
                .and_then(|r| r);
            slot.as_mut().expect("database slot").setup = None;
            result
        }
        None => Ok(()),
    };
    let written = match slot.as_mut() {
        Some(db) => join_writers(&mut db.writer_tasks).await,
        None => Ok(0),
    };
    let collection_time = collection_started.elapsed();
    setup_result?;
    written?;
    let collected = collected?;

    let partial = collected.results.iter().any(|r| !r.status.scope_complete());
    let status = if partial { "partial" } else { "complete" };
    if slot.is_some() && collected.account.is_none() {
        return Err(Error::Sweep(
            "GetCallerIdentity returned no account, so the rows cannot be scoped to one; nothing was made current"
                .into(),
        ));
    }
    let report_sweep_id = slot.as_ref().map(|d| d.sweep_id);
    let header = |commit, error| Header {
        status,
        sweep_id: report_sweep_id,
        account: collected.account.clone(),
        credentials_source: first.source.to_string(),
        regions: collected.regions.clone(),
        timeline: Timeline {
            credentials: credentials_time,
            setup: setup_time,
            identity: collected.identity,
            discovery: collected.discovery,
            collection: collection_time,
            commit,
            total: t0.elapsed(),
        },
        cpu: report::cpu_time(),
        error,
        lanes: lanes.snapshot(),
    };

    let commit_started = Instant::now();
    let mut stale = 0_u64;
    if let Some(db) = slot.as_ref() {
        let account = collected.account.clone().unwrap_or_default();
        // The stored report carries the timings known before the commit.
        let stored = Report::build(header(Duration::ZERO, None), &collected.results);
        let finish = Finish {
            sweep_id: db.sweep_id,
            status,
            account: &account,
            regions: &collected.regions,
            resources: count(stored.rows),
            requests: count(stored.requests),
            retries: count(stored.retries),
            wall_ms: count(u64::try_from(stored.timeline.total.as_millis()).unwrap_or(u64::MAX)),
            report: stored.to_json(),
            outcomes: &collected.results,
        };
        stale = pg::finalize(&db.control, &finish).await?;
    }
    // Record publication before optional retention. If the grace timeout interrupts
    // prune, run() can return this confirmed report instead of claiming failure.
    if slot.is_some() {
        let mut published =
            Report::build(header(commit_started.elapsed(), None), &collected.results);
        published.stale_scopes = stale;
        slot.as_mut().expect("database slot").published_report = Some(published);
    }
    if let Some(db) = slot.as_ref() {
        // Retention runs after the commit. Its failure does not fail the sweep.
        let tables: Vec<&str> = ops.iter().map(|e| e.meta.table).collect();
        let forget = cfg
            .forget_scopes_older_than_days
            .and_then(|d| i32::try_from(d).ok());
        if let Err(e) = pg::prune(
            &db.control,
            &tables,
            db.sweep_id,
            i64::from(cfg.keep),
            forget,
        )
        .await
        {
            eprintln!(
                "fastsweep: warning: retention failed after the commit; the sweep stands: {e}"
            );
        }
    }
    let commit_time = commit_started.elapsed();
    let mut report = Report::build(header(commit_time, None), &collected.results);
    report.stale_scopes = stale;
    Ok(report)
}

/// Waits for every writer and returns the rows they stored. The first error wins.
async fn join_writers(tasks: &mut Vec<JoinHandle<Result<u64>>>) -> Result<u64> {
    let mut stored = 0_u64;
    let mut first_error = None;
    while let Some(task) = tasks.last_mut() {
        // Keep the handle in `tasks` until its await completes. If our caller is
        // cancelled while a COPY is in flight, dropping its future must not detach
        // the task (and allow the server transaction to commit after cleanup).
        let result = task.await;
        tasks.pop();
        match result {
            Ok(Ok(rows)) => stored += rows,
            Ok(Err(e)) => {
                first_error.get_or_insert(e);
            }
            Err(_) => {
                first_error.get_or_insert(Error::Database("writer task panicked".into()));
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(stored),
    }
}

fn count(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// TLS roots: the `--ca-file` certificates when given, else the system roots.
/// `None` when the system has no usable roots; a connection that needs TLS then fails.
fn tls_config(ca_file: Option<&Path>) -> Result<Option<Arc<rustls::ClientConfig>>> {
    let mut roots = RootCertStore::empty();
    match ca_file {
        Some(path) => {
            let pem = read_bounded(path)?;
            let certs = CertificateDer::pem_slice_iter(&pem)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| {
                    Error::Usage(format!("{} is not a PEM certificate file", path.display()))
                })?;
            let (added, _) = roots.add_parsable_certificates(certs);
            if added == 0 {
                return Err(Error::Usage(format!(
                    "{} holds no certificates",
                    path.display()
                )));
            }
        }
        None => {
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            if roots.is_empty() {
                return Ok(None);
            }
        }
    }
    fastpath::http::tls_config(roots)
        .map(Some)
        .map_err(|e| Error::Usage(format!("TLS configuration: {e}")))
}

fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path)
        .map_err(|e| Error::Usage(format!("cannot open {}: {}", path.display(), e.kind())))?;
    let mut bytes = Vec::new();
    file.take(MAX_CA_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Usage(format!("cannot read {}: {}", path.display(), e.kind())))?;
    if bytes.len() as u64 > MAX_CA_FILE {
        return Err(Error::Usage(format!(
            "{} is larger than 1 MiB",
            path.display()
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_provider_options_are_independent_of_collector_override() {
        let over = crate::endpoints::Override::parse("http://127.0.0.1:9999").expect("override");
        let (provider, verifier) = credential_options(None, Some(&over));
        assert!(provider.sts_endpoint.is_none());
        assert!(provider.sts_connect_authority.is_none());
        assert!(provider.sts_override_tls.is_none());
        assert!(provider.tls.is_none());
        assert_eq!(
            verifier.sts_connect_authority.as_deref(),
            Some("127.0.0.1:9999")
        );
        assert_eq!(verifier.sts_override_tls, Some(false));
    }

    fn scratch_file(name: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fastsweep-tls-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join(name);
        std::fs::write(&path, text).expect("write");
        path
    }

    #[test]
    fn a_ca_file_becomes_the_only_trusted_roots() {
        let certified =
            rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).expect("cert");
        let path = scratch_file("ca.pem", &certified.cert.pem());
        let tls = tls_config(Some(&path)).expect("tls");
        assert!(tls.is_some());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_ca_file_without_certificates_is_refused() {
        let path = scratch_file("empty.pem", "not a certificate\n");
        let Err(err) = tls_config(Some(&path)) else {
            panic!("a file without certificates must be refused");
        };
        assert!(matches!(err, Error::Usage(_)), "{err}");
        let _ = std::fs::remove_file(&path);
    }

    /// The grace path: a sweep whose bounded future expires while it holds the
    /// database handle is still failed, because the handle lives outside that future.
    /// Run with `--test-threads=1`, since the PostgreSQL tests share one schema.
    #[tokio::test]
    #[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database; use --test-threads=1"]
    async fn the_grace_path_marks_the_open_sweep_failed() {
        let url =
            std::env::var("FASTSWEEP_TEST_DATABASE_URL").expect("set FASTSWEEP_TEST_DATABASE_URL");
        let (cfg, choice) = pg::parse_url(&url).expect("url");
        let tls = pg::tls_for(choice, None).await.expect("tls");
        let reset = pg::connect(&cfg, choice, tls.clone())
            .await
            .expect("connect");
        reset
            .batch_execute("DROP SCHEMA IF EXISTS fastsweep CASCADE")
            .await
            .expect("reset");
        drop(reset);

        let mut slot: Option<Db> = None;
        // Opens the sweep, then never finishes: the timeout drops this future, as the grace bound does.
        let stuck = async {
            slot = Some(Db::open(&url, None, 1).await.expect("open"));
            std::future::pending::<()>().await;
        };
        let _ = tokio::time::timeout(Duration::from_secs(60), stuck).await;
        let sweep_id = slot
            .as_ref()
            .expect("the handle survives the timeout")
            .sweep_id;
        fail_slot(&mut slot, &Error::Sweep("grace period exceeded".into())).await;

        let check = pg::connect(&cfg, choice, tls).await.expect("check");
        let row = check
            .query_one(
                &format!("SELECT status FROM fastsweep.sweeps WHERE id = {sweep_id}"),
                &[],
            )
            .await
            .expect("sweep row");
        let status: String = row.get(0);
        assert_eq!(status, "failed");
    }
}
