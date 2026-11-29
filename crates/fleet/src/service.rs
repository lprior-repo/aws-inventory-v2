//! A fixed-plan warm worker. The catalog, TLS pool, dense execution index and
//! bounded credential-provider cache survive successive durable jobs.
//!
//! Socket, heartbeat and per-job cancellation tasks own their resources in
//! JoinSets. The borrowing collection loop remains on the parent task, while
//! those independently polled tasks stay responsive during block_in_place.

mod execution;
mod monitor;

use inventory_control::{ControlStore, Endpoint, Error, Lease, Result, Server, ServerSignals};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::PgStore;
use inventory_fleet_core::FleetPlan;
use serde::Serialize;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use crate::{PgRunner, RunnerOptions};

#[derive(Debug, Default, Serialize)]
pub struct ServiceSummary {
    pub jobs_finished: u64,
    pub jobs_complete: u64,
    pub jobs_partial: u64,
    pub jobs_cancelled: u64,
    pub jobs_failed: u64,
    pub writer: Option<inventory_writer::WriterStats>,
}

/// Call on Tokio's multithread runtime. SIGINT/SIGTERM must cancel `abort`
/// from an independently spawned task. A socket Drain finishes the active job.
pub async fn run(
    plan: &FleetPlan,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    control: ControlStore,
    endpoint: &Endpoint,
    options: RunnerOptions,
    abort: CancellationToken,
) -> Result<ServiceSummary> {
    let result = run_open(plan, catalog, store, &control, endpoint, options, abort).await;
    let closed = monitor::bounded(&control, async {
        control.close().await;
        Ok(())
    })
    .await;
    if let Err(error) = closed {
        tracing::warn!(code = error.code(), "control pool close deadline");
        return result.and(Err(error));
    }
    result
}

async fn run_open(
    plan: &FleetPlan,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    control: &ControlStore,
    endpoint: &Endpoint,
    options: RunnerOptions,
    abort: CancellationToken,
) -> Result<ServiceSummary> {
    if !matches!(options.resume, inventory_sweep::ResumeMode::IfPresent) {
        return Err(Error::Invalid("warm service requires if-present resume"));
    }
    let shard = options.shard;
    let runner = PgRunner::new(plan, catalog, store, options)
        .map_err(|_| Error::Invalid("fleet runner initialization"))?;
    let lease = monitor::bounded(control, control.acquire()).await?;
    let signals = ServerSignals::default();
    let server = match Server::bind_endpoint(
        endpoint,
        control.clone(),
        lease.clone(),
        signals.clone(),
    )
    .await
    {
        Ok(server) => server,
        Err(error) => {
            let released = monitor::bounded(control, control.release(&lease)).await;
            if let Err(release) = released {
                tracing::warn!(code = release.code(), "release after socket failure");
            }
            return Err(error);
        }
    };
    let mut tasks = JoinSet::new();
    spawn_service_tasks(&mut tasks, server, control, &lease, &signals, &abort);
    tracing::info!(
        service = control.name().as_str(),
        epoch = lease.epoch(),
        "warm fleet worker ready"
    );
    let result = execution::jobs(plan, shard, &runner, control, &lease, &signals, &abort).await;
    signals.draining.cancel();
    // Parent has now finalized or failed its active job. Stop and join all
    // separately polled services before releasing ownership or closing pools.
    signals.stop.cancel();
    let mut task_error = None;
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(error)) => task_error = Some(error),
            Err(_) => task_error = Some(Error::Task),
        }
    }
    let released = monitor::bounded(control, control.release(&lease)).await;
    if let Some(error) = task_error {
        return Err(error);
    }
    released?;
    result
}

fn spawn_service_tasks(
    tasks: &mut JoinSet<Result<()>>,
    server: Server,
    control: &ControlStore,
    lease: &Lease,
    signals: &ServerSignals,
    abort: &CancellationToken,
) {
    let server_abort = abort.clone();
    let server_signals = signals.clone();
    tasks.spawn(async move {
        let abort_guard = server_abort.clone().drop_guard();
        let drain_guard = server_signals.draining.clone().drop_guard();
        let result = server.run().await;
        if result.is_ok() {
            drop(abort_guard.disarm());
            drop(drain_guard.disarm());
        }
        result
    });
    let control = control.clone();
    let lease = lease.clone();
    let signals = signals.clone();
    let abort = abort.clone();
    tasks.spawn(async move {
        let abort_guard = abort.clone().drop_guard();
        let drain_guard = signals.draining.clone().drop_guard();
        let result = monitor::lease(&control, &lease, &signals, &abort).await;
        if result.is_ok() {
            drop(abort_guard.disarm());
            drop(drain_guard.disarm());
        }
        result
    });
}
