//! One sweep from start to commit: credentials, TLS roots, the database
//! transaction, collection, and the final COMMIT.
//!
//! A sweep is `complete` when every chain finished OK, and `partial` when any
//! chain did not (including the deadline). Only a fatal error is `failed`, and
//! then the transaction is rolled back. Rows from chains that did not finish OK
//! never become current: see `pg::finalize`.

use crate::chain::{Batch, BufferPool, DnsCache, Shared, Status, Stop};
use crate::config::Config;
use crate::creds;
use crate::pg::{self, SslChoice};
use crate::report::{self, Header, Report, Timeline};
use crate::{Error, Result, schedule};
use rustls::RootCertStore;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::JoinHandle;

/// Batches queued for the writer. Chains wait when it is full.
const CHANNEL_CAPACITY: usize = 64;
const MAX_CA_FILE: u64 = 1 << 20;
/// Time allowed after the deadline for the final COMMIT and cleanup. Past this,
/// the sweep is abandoned and its connections close, which rolls the transaction back.
const GRACE: Duration = Duration::from_secs(30);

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
    let result =
        match tokio::time::timeout_at(deadline + GRACE, sweep(&cfg, t0, &stop_tx, stop_rx)).await {
            Ok(result) => result,
            Err(_) => Err(Error::Sweep(
                "the sweep did not finish within the deadline plus its grace period".into(),
            )),
        };
    if result.is_err() {
        // Anything still running stops now and releases its writer sender.
        let _ = stop_tx.send(Stop::Aborted);
    }
    timer.abort();
    result
}

/// The control connection and the transaction's connection of one sweep.
struct Db {
    /// Autocommit connection: setup and the failure path. Holds the sweep lock.
    control: tokio_postgres::Client,
    /// Connection the writer's COPYs run on, inside the open transaction.
    writer: Arc<tokio_postgres::Client>,
    sweep_id: i64,
}

impl Db {
    async fn open(
        config: &tokio_postgres::Config,
        choice: SslChoice,
        tls: Option<Arc<rustls::ClientConfig>>,
    ) -> Result<Self> {
        let control = pg::connect(config, choice, tls.clone()).await?;
        let sweep_id = pg::setup(&control, fastpath::ops::ALL).await?;
        let writer = match pg::connect(config, choice, tls).await {
            Ok(client) => Arc::new(client),
            Err(e) => {
                let _ = pg::mark_failed(&control, sweep_id, &e.to_string()).await;
                return Err(e);
            }
        };
        if let Err(e) = pg::begin(&writer).await {
            let _ = pg::mark_failed(&control, sweep_id, &e.to_string()).await;
            return Err(e);
        }
        Ok(Self {
            control,
            writer,
            sweep_id,
        })
    }

    /// Rolls back and marks the sweep failed. Errors here are dropped: the
    /// original error is what the user needs to see.
    async fn fail(&self, error: &Error) {
        pg::rollback(&self.writer).await;
        let _ = pg::mark_failed(&self.control, self.sweep_id, &error.to_string()).await;
    }
}

async fn sweep(
    cfg: &Config,
    t0: Instant,
    stop_tx: &watch::Sender<Stop>,
    stop_rx: watch::Receiver<Stop>,
) -> Result<Report> {
    let profile = cfg.profile.clone();
    let loaded = tokio::task::spawn_blocking(move || creds::load(profile.as_deref()))
        .await
        .map_err(|_| Error::Credentials("credential loading panicked".into()))??;
    let credentials_time = t0.elapsed();
    let ca_file = cfg.ca_file.clone();
    let tls = tokio::task::spawn_blocking(move || tls_config(ca_file.as_deref()))
        .await
        .map_err(|_| Error::Usage("TLS setup panicked".into()))??;

    let setup_started = Instant::now();
    let db = match &cfg.database_url {
        Some(url) => {
            let (config, choice) = pg::parse_url(url)?;
            if choice == SslChoice::Require {
                eprintln!(
                    "fastsweep: warning: sslmode=require encrypts the database connection \
                     but does not verify the server certificate; use sslmode=verify-full to verify it"
                );
            }
            let pg_tls = pg::tls_for(choice, cfg.pg_ca_file.as_deref()).await?;
            Some(Db::open(&config, choice, pg_tls).await?)
        }
        None => None,
    };
    let setup_time = setup_started.elapsed();

    let pool = Arc::new(BufferPool::default());
    let (sink, writer_task) = match &db {
        Some(db) => {
            let (tx, rx) = mpsc::channel::<Batch>(CHANNEL_CAPACITY);
            let writer = db.writer.clone();
            let stop = stop_tx.clone();
            let writer_pool = pool.clone();
            let task: JoinHandle<Result<u64>> = tokio::spawn(async move {
                let result = pg::write(writer, rx, writer_pool).await;
                if result.is_err() {
                    // Stop the chains now, so they do not collect rows nobody will store.
                    let _ = stop.send(Stop::Aborted);
                }
                result
            });
            (Some(tx), Some(task))
        }
        None => (None, None),
    };
    // Budget permits are KiB, so the budget bounds the memory of batches in flight.
    let budget_units = (cfg.max_buffer_bytes / 1024).max(1);
    let shared = Shared {
        sweep_id: db.as_ref().map_or(0, |d| d.sweep_id),
        t0,
        credentials: Arc::new(loaded.credentials),
        tls,
        over: cfg.endpoint_override.clone(),
        request_timeout: cfg.request_timeout,
        permits: Arc::new(Semaphore::new(cfg.max_connections)),
        stop: stop_rx,
        sink,
        budget: Arc::new(Semaphore::new(budget_units)),
        budget_units,
        pool,
        dns: Arc::new(DnsCache::default()),
    };

    let collection_started = Instant::now();
    let collected = schedule::collect(
        shared,
        fastpath::ops::ALL,
        cfg.services.as_deref(),
        cfg.regions.clone(),
        &cfg.home_region,
    )
    .await;
    // The writer ends once every sender is gone. `collect` drops all of them,
    // on success and on error alike.
    let written = match writer_task {
        Some(task) => task
            .await
            .map_err(|_| Error::Sweep("writer task panicked".into()))
            .and_then(|r| r),
        None => Ok(0),
    };
    let collection_time = collection_started.elapsed();
    let collected = match (collected, written) {
        (Ok(collected), Ok(_)) => collected,
        (Err(e), _) | (Ok(_), Err(e)) => {
            if let Some(db) = &db {
                db.fail(&e).await;
            }
            return Err(e);
        }
    };

    let partial = collected.results.iter().any(|r| r.status != Status::Ok);
    let status = if partial { "partial" } else { "complete" };
    let timeline = |commit| Timeline {
        credentials: credentials_time,
        setup: setup_time,
        identity: collected.identity,
        discovery: collected.discovery,
        collection: collection_time,
        commit,
        total: t0.elapsed(),
    };
    let header = |commit, error| Header {
        status,
        sweep_id: db.as_ref().map(|d| d.sweep_id),
        account: collected.account.clone(),
        credentials_source: loaded.source.to_string(),
        regions: collected.regions.clone(),
        timeline: timeline(commit),
        cpu: report::cpu_time(),
        error,
    };

    let commit_started = Instant::now();
    if let Some(db) = &db {
        // The stored report carries the timings known before the commit.
        let stored = Report::build(header(Duration::ZERO, None), &collected.results);
        let finish = pg::Finish {
            sweep_id: db.sweep_id,
            status,
            account: collected.account.as_deref(),
            regions: &collected.regions,
            resources: count(stored.rows),
            requests: count(stored.requests),
            retries: count(stored.retries),
            wall_ms: count(u64::try_from(stored.timeline.total.as_millis()).unwrap_or(u64::MAX)),
            report: stored.to_json(),
            outcomes: &collected.results,
            keep: i64::from(cfg.keep),
        };
        let committed = match pg::finalize(&db.writer, &finish).await {
            Ok(()) => pg::commit(&db.writer).await,
            Err(e) => Err(e),
        };
        if let Err(e) = committed {
            db.fail(&e).await;
            return Err(e);
        }
    }
    let commit_time = commit_started.elapsed();
    Ok(Report::build(header(commit_time, None), &collected.results))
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
}
