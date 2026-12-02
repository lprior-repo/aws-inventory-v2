use super::*;
use crate::cli::{FleetResume, FleetRunArgs};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry};
use inventory_fleet::{PgRunner, RunnerOptions};
use inventory_sweep::ResumeMode;
use inventory_writer::{Writer, WriterHandle, WriterOptions};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
mod e2e;
pub(super) use e2e::run as e2e;
#[cfg(unix)]
mod daemon;
#[cfg(unix)]
pub(super) use daemon::daemon;

pub(super) async fn run(options: FleetRunArgs) -> Result<ExitCode> {
    let cancel = CancellationToken::new();
    let mut timings = CollectionTimings::default();
    let result = with_signal(&cancel, execute(options, &cancel, &mut timings)).await?;
    let code = collection_code(&result.report, cancel.is_cancelled());
    write_json(&result.report)?;
    write_aws_throttling(&result.report.aws_limits)?;
    Ok(code)
}

#[derive(Default, serde::Serialize)]
struct CollectionTimings {
    prepare_ms: u64,
    store_open_ms: u64,
    collect_ms: u64,
    writer_drain_ms: u64,
    writer_drain_complete: bool,
    store_close_ms: u64,
    store_close_complete: bool,
}

struct Collected {
    report: inventory_fleet::FleetReport,
    accounts: Vec<String>,
    catalog_digest: String,
}

async fn execute(
    options: FleetRunArgs,
    cancel: &CancellationToken,
    timings: &mut CollectionTimings,
) -> Result<Collected> {
    let started = std::time::Instant::now();
    let plan = read_plan(&options.input.plan, &Host::probe())?;
    let shard = Shard::new(options.input.shard_index, options.input.shard_count)?;
    let bytes = read_catalog(&options.input.catalog)?;
    let full_catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let selected = if plan.services().is_empty() {
        None
    } else {
        Some(RuntimeCatalog::from_bytes(&bytes)?.select_services(plan.services())?)
    };
    let catalog = match &selected {
        Some(catalog) => catalog,
        None => &full_catalog,
    };
    let accounts = plan
        .selected(shard)
        .map(|target| target.account().to_owned())
        .collect();
    let catalog_digest = base16ct::lower::encode_string(catalog.source_digest());
    let value = std::env::var(&options.database_env)
        .with_context(|| format!("set {} to the PostgreSQL URL", options.database_env))?;
    let url = DatabaseUrl::parse(&value)?;
    timings.prepare_ms = elapsed_ms(started);
    ensure!(
        !cancel.is_cancelled(),
        "fleet cancelled before database initialization"
    );
    let started = std::time::Instant::now();
    let opened = tokio::select! {
        biased;
        () = cancel.cancelled() => anyhow::bail!("fleet cancelled during database initialization"),
        result = open_store(&url, &full_catalog, &options) => result,
    };
    timings.store_open_ms = elapsed_ms(started);
    let store = Arc::new(opened?);
    let grace =
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds));
    let writer = match start_writer(&store, &options) {
        Ok(writer) => writer,
        Err(error) => {
            close_store(store, grace).await?;
            return Err(error);
        }
    };
    let handle = writer.as_ref().map(Writer::handle);
    let started = std::time::Instant::now();
    let result = match validate_store_catalog(&store, &full_catalog, &options, cancel).await {
        Ok(()) => collect(&plan, catalog, &store, shard, options, handle, cancel).await,
        Err(error) => Err(error),
    };
    timings.collect_ms = elapsed_ms(started);
    let report = settle(result, writer, store, grace, timings).await?;
    Ok(Collected {
        report,
        accounts,
        catalog_digest,
    })
}

async fn settle(
    result: Result<inventory_fleet::FleetReport>,
    writer: Option<Writer>,
    store: Arc<PgStore>,
    grace: std::time::Duration,
    timings: &mut CollectionTimings,
) -> Result<inventory_fleet::FleetReport> {
    // Accepted writes are owned obligations. Cancellation stops AWS admission,
    // then this bounded drain settles them before closing the database pool.
    let started = std::time::Instant::now();
    let drained = drain_writer(writer, grace).await;
    timings.writer_drain_ms = elapsed_ms(started);
    timings.writer_drain_complete = drained.is_ok();
    let started = std::time::Instant::now();
    let closed = close_store(store, grace).await;
    timings.store_close_ms = elapsed_ms(started);
    timings.store_close_complete = closed.is_ok();
    let mut report = result?;
    report.writer = drained?;
    closed?;
    Ok(report)
}

fn elapsed_ms(started: std::time::Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn collection_code(report: &inventory_fleet::FleetReport, cancelled: bool) -> ExitCode {
    if report.complete {
        ExitCode::SUCCESS
    } else if cancelled {
        ExitCode::from(130)
    } else {
        ExitCode::from(2)
    }
}

async fn close_store(store: Arc<PgStore>, grace: std::time::Duration) -> Result<()> {
    let store = Arc::try_unwrap(store)
        .map_err(|_| anyhow::anyhow!("inventory store still borrowed after writer/task drain"))?;
    tokio::time::timeout(grace, store.close())
        .await
        .context("inventory pool close exceeded shutdown grace")?;
    Ok(())
}

fn start_writer(store: &Arc<PgStore>, options: &FleetRunArgs) -> Result<Option<Writer>> {
    if options.direct_page_commits {
        return Ok(None);
    }
    let config: WriterOptions = match &options.writer_options {
        Some(path) => serde_json::from_slice(&read_bounded(path, 65_536)?)?,
        None => WriterOptions::default(),
    };
    Ok(Some(Writer::start(Arc::clone(store), config)?))
}

async fn drain_writer(
    writer: Option<Writer>,
    grace: std::time::Duration,
) -> Result<Option<inventory_writer::WriterStats>> {
    match writer {
        Some(writer) => {
            let result = writer.drain(grace).await;
            if let Err(error) = &result {
                tracing::error!(%error, "database writer did not finish cleanly");
            }
            Ok(Some(result?))
        }
        None => Ok(None),
    }
}

async fn open_store(
    url: &DatabaseUrl,
    catalog: &RuntimeCatalog<'_>,
    options: &FleetRunArgs,
) -> Result<PgStore> {
    tokio::time::timeout(
        std::time::Duration::from_millis(options.database_startup_timeout_ms),
        open_store_inner(url, catalog, options),
    )
    .await
    .context("database initialization exceeded startup deadline")?
}

async fn open_store_inner(
    url: &DatabaseUrl,
    catalog: &RuntimeCatalog<'_>,
    options: &FleetRunArgs,
) -> Result<PgStore> {
    let mut config = PgWriteConfig::new(options.database_connections)?;
    if let Some(rows) = options.copy_min_rows {
        config = config.with_copy_min_rows(rows);
    }
    let store = if let Some(store) = PgStore::is_ready(url, config, catalog).await? {
        store
    } else {
        ensure!(
            !matches!(options.resume, FleetResume::Required),
            "cannot resume a missing inventory schema"
        );
        PgStore::create(
            url,
            SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?,
            config,
        )
        .await?
    };
    Ok(store)
}

async fn validate_store_catalog(
    store: &PgStore,
    full_catalog: &RuntimeCatalog<'_>,
    options: &FleetRunArgs,
    cancel: &CancellationToken,
) -> Result<()> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => anyhow::bail!("fleet cancelled during catalog validation"),
        result = tokio::time::timeout(
            std::time::Duration::from_millis(options.database_startup_timeout_ms),
            store.validate_runtime_catalog(full_catalog),
        ) => { result.context("database catalog validation exceeded startup deadline")??; },
    }
    Ok(())
}

async fn collect(
    plan: &FleetPlan,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    shard: Shard,
    options: FleetRunArgs,
    writer: Option<WriterHandle>,
    cancel: &CancellationToken,
) -> Result<inventory_fleet::FleetReport> {
    let resume = match options.resume {
        FleetResume::Fresh => ResumeMode::Fresh,
        FleetResume::IfPresent => ResumeMode::IfPresent,
        FleetResume::Required => ResumeMode::Required,
    };
    let runner = PgRunner::new(
        plan,
        catalog,
        store,
        RunnerOptions {
            resume,
            shard,
            endpoint: options.endpoint,
            ca_bundle: options.ca_bundle,
            retain_target_credentials: 0,
            writer,
            quota_state_entries: usize::try_from(options.quota_state_entries)?,
        },
    )
    .await?;
    let result = inventory_fleet::run_parallel(plan, shard, &runner, cancel.clone()).await;
    let result = match result {
        Ok(mut report) => {
            report.transport = Some(runner.transport());
            report.quota = Some(runner.quota_statistics());
            report.global_projection = projection_snapshot(
                runner.projection(),
                cancel,
                std::time::Duration::from_secs(u64::from(
                    plan.budget().spec().shutdown_grace_seconds,
                )),
            )
            .await;
            Ok(report)
        }
        Err(error) => Err(error),
    };
    Ok(result?)
}

async fn with_signal<T: Send>(
    cancel: &CancellationToken,
    work: impl std::future::Future<Output = Result<T>> + Send,
) -> Result<T> {
    // run_parallel joins scoped worker threads inside block_in_place. Its
    // cancellation observer must be independently polled by the runtime.
    // Register Unix signals before preparation, own exactly one observer,
    // settle accepted work, and join the observer on every result.
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        cancel,
        crate::signal_watcher::shutdown_watch()?,
        |error| tracing::warn!(%error, "signal watcher failed"),
    );
    let result = work.await;
    watcher.finish("joining fleet signal watcher").await?;
    result
}

async fn projection_snapshot(
    work: impl std::future::Future<
        Output = std::result::Result<
            inventory_fleet::ProjectionReport,
            inventory_fleet::RunFailure,
        >,
    >,
    cancel: &CancellationToken,
    timeout: std::time::Duration,
) -> Option<inventory_fleet::ProjectionReport> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => None,
        result = tokio::time::timeout(timeout, work) => match result {
            Ok(Ok(state)) => Some(state),
            Ok(Err(error)) => {
                tracing::warn!(%error, "global projection snapshot unavailable after collection");
                None
            }
            Err(_) => {
                tracing::warn!("global projection snapshot exceeded shutdown grace");
                None
            }
        }
    }
}

fn write_aws_throttling(limits: &[inventory_sweep::BucketLimit]) -> Result<()> {
    let mut output = std::io::stderr().lock();
    writeln!(output, "AWS throttling observed")?;
    writeln!(
        output,
        "bucket | requests | throttles | peak in-flight | in-flight at first throttle | adaptive target"
    )?;
    let mut never_throttled = 0_u64;
    for limit in limits {
        if limit.throttles == 0 {
            never_throttled = never_throttled.saturating_add(1);
            continue;
        }
        writeln!(
            output,
            "{} | {} | {} | {} | {} | {}",
            limit.bucket,
            limit.requests,
            limit.throttles,
            limit.peak_in_flight,
            limit
                .in_flight_at_first_throttle
                .map_or_else(|| "unknown".to_owned(), |value| value.to_string()),
            limit
                .concurrency_target
                .map_or_else(|| "unlimited".to_owned(), |value| value.to_string())
        )?;
    }
    writeln!(output, "Never-throttled buckets: {never_throttled}")?;
    writeln!(
        output,
        "Observed thresholds; AWS does not publish most read-API rate quotas."
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{future, time::Duration};

    #[tokio::test(start_paused = true)]
    async fn final_projection_deadline_does_not_hold_cli_open() {
        let cancel = CancellationToken::new();
        let started = tokio::time::Instant::now();
        let result = projection_snapshot(future::pending(), &cancel, Duration::from_secs(3)).await;
        assert!(result.is_none());
        assert_eq!(started.elapsed(), Duration::from_secs(3));
    }

    #[tokio::test(start_paused = true)]
    async fn final_projection_cancellation_wins_without_polling_io() {
        let cancel = CancellationToken::new();
        let polled = std::sync::atomic::AtomicBool::new(false);
        cancel.cancel();
        let result = projection_snapshot(
            async {
                polled.store(true, std::sync::atomic::Ordering::Relaxed);
                Ok(inventory_fleet::ProjectionReport {
                    pending: 0,
                    rebuild_required: false,
                })
            },
            &cancel,
            Duration::from_secs(60),
        )
        .await;
        assert!(result.is_none());
        assert!(!polled.load(std::sync::atomic::Ordering::Relaxed));
    }
}
