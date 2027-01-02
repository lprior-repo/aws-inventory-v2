use super::{ExitCode, Host, Result, read_bounded, read_catalog, read_plan};
use crate::cli::{FleetResume, FleetRunArgs};
use anyhow::{Context, ensure};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig};
use inventory_fleet::{PgRunner, RunnerOptions};
use inventory_fleet_core::{FleetPlan, Shard};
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
    let result = with_signal(&cancel, Box::pin(execute(options, &cancel, &mut timings))).await?;
    let code = collection_code(&result.report, cancel.is_cancelled());
    crate::command_output::write_report(&result.report)?;
    crate::command_output::write_aws_throttling(
        &mut std::io::stderr().lock(),
        &result.report.aws_limits,
    )?;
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

fn selected_catalog<'a>(
    catalog: &RuntimeCatalog<'a>,
    services: &[String],
) -> Result<Option<RuntimeCatalog<'a>>> {
    if services.is_empty() {
        return Ok(None);
    }
    Ok(Some(catalog.selected_services(services)?))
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
    let full_catalog = CompleteCatalog::from_bytes(&bytes)?;
    let selected = selected_catalog(&full_catalog, plan.services())?;
    let catalog: &RuntimeCatalog<'_> = match &selected {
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
    let next_started = std::time::Instant::now();
    let opened = tokio::select! {
        biased;
        () = cancel.cancelled() => anyhow::bail!("fleet cancelled during database initialization"),
        result = open_store(&url, &full_catalog, &options) => result,
    };
    timings.store_open_ms = elapsed_ms(next_started);
    let store = Arc::new(opened?);
    let grace =
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds));
    let writer = match start_writer(&store, &options) {
        Ok(writer) => writer,
        Err(error) => {
            return crate::command_output::settle(Err(error), close_store(store, grace).await);
        }
    };
    let handle = writer.as_ref().map(Writer::handle);
    let collect_started = std::time::Instant::now();
    let result = match validate_store_catalog(&store, &full_catalog, &options, cancel).await {
        Ok(()) => {
            let context = FleetContext {
                plan: &plan,
                catalog,
                store: &store,
            };
            collect(&context, shard, &options, handle, cancel).await
        }
        Err(error) => Err(error),
    };
    timings.collect_ms = elapsed_ms(collect_started);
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
    let started_drain = std::time::Instant::now();
    let drained = drain_writer(writer, grace).await;
    timings.writer_drain_ms = elapsed_ms(started_drain);
    timings.writer_drain_complete = drained.is_ok();
    let started = std::time::Instant::now();
    let remaining = grace.saturating_sub(started_drain.elapsed());
    let closed = close_store(store, remaining).await;
    timings.store_close_ms = elapsed_ms(started);
    timings.store_close_complete = closed.is_ok();
    let with_drain = result.and_then(|mut report| {
        report.writer = drained?;
        Ok(report)
    });
    crate::command_output::settle(with_drain, closed)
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
    let inner_store = Arc::try_unwrap(store)
        .map_err(|_| anyhow::anyhow!("inventory store still borrowed after writer/task drain"))?;
    tokio::time::timeout(grace, inner_store.close())
        .await
        .context("inventory pool close exceeded shutdown grace")?;
    Ok(())
}

fn start_writer(store: &Arc<PgStore>, options: &FleetRunArgs) -> Result<Option<Writer>> {
    if options.direct_page_commits {
        return Ok(None);
    }
    let config: WriterOptions = match &options.writer_options {
        Some(path) => {
            let bytes = read_bounded(path, 65_536)?;
            toml::from_str(std::str::from_utf8(&bytes)?)?
        }
        None => WriterOptions::default(),
    };
    Ok(Some(Writer::start(Arc::clone(store), config)?))
}

async fn drain_writer(
    writer: Option<Writer>,
    grace: std::time::Duration,
) -> Result<Option<inventory_writer::WriterStats>> {
    match writer {
        Some(present_writer) => {
            let result = present_writer.drain(grace).await;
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
    catalog: &CompleteCatalog<'_>,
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
    catalog: &CompleteCatalog<'_>,
    options: &FleetRunArgs,
) -> Result<PgStore> {
    let mut config = PgWriteConfig::new(options.database_connections)?;
    if let Some(rows) = options.copy_min_rows {
        config = config.with_copy_min_rows(rows);
    }
    let probe = PgStore::probe(url, config).await?;
    ensure!(
        probe.is_ready() || !matches!(options.resume, FleetResume::Required),
        "cannot resume a missing inventory schema"
    );
    let store = probe.open_or_create(catalog).await?;
    Ok(store)
}

async fn validate_store_catalog(
    store: &PgStore,
    full_catalog: &CompleteCatalog<'_>,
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

struct FleetContext<'a, 'catalog> {
    plan: &'a FleetPlan,
    catalog: &'a RuntimeCatalog<'catalog>,
    store: &'a PgStore,
}

async fn collect(
    context: &FleetContext<'_, '_>,
    shard: Shard,
    options: &FleetRunArgs,
    writer: Option<WriterHandle>,
    cancel: &CancellationToken,
) -> Result<inventory_fleet::FleetReport> {
    let plan = context.plan;
    let catalog = context.catalog;
    let store = context.store;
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
            endpoint: options.endpoint.clone(),
            ca_bundle: options.ca_bundle.clone(),
            retain_target_credentials: 0,
            writer,
            quota_state_entries: usize::try_from(options.quota_state_entries)?,
            collect_aws_limits: true,
        },
    )
    .await?;
    let result = inventory_fleet::run_parallel(plan, shard, &runner, cancel.clone()).await;
    let inner_result = match result {
        Ok(mut report) => {
            report.transport = Some(runner.transport());
            report.quota = Some(runner.quota_statistics());
            report.global_projection = projection_snapshot(
                runner.projection(),
                cancel,
                // Optional reporting must not consume the writer drain grace.
                std::time::Duration::from_millis(250),
            )
            .await;
            Ok(report)
        }
        Err(error) => Err(error),
    };
    Ok(inner_result?)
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
    crate::command_output::settle(result, watcher.finish("joining fleet signal watcher").await)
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
                tracing::warn!("global projection snapshot exceeded reporting deadline");
                None
            }
        }
    }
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
