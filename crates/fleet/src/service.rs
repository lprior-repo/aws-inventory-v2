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

struct ServiceContext<'a> {
    store: &'a ControlStore,
    lease: &'a Lease,
    signals: &'a ServerSignals,
    abort: &'a CancellationToken,
}

#[derive(Debug, Default, Serialize)]
pub struct ServiceSummary {
    pub jobs_finished: u64,
    pub jobs_complete: u64,
    pub jobs_partial: u64,
    pub jobs_cancelled: u64,
    pub jobs_failed: u64,
    pub writer: Option<inventory_writer::WriterStats>,
}

pub async fn run(
    plan: &FleetPlan,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    control: ControlStore,
    endpoint: &Endpoint,
    options: RunnerOptions,
    abort: CancellationToken,
) -> Result<ServiceSummary> {
    let result = run_open((plan, catalog), store, (&control, endpoint), options, abort).await;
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
    (plan, catalog): (&FleetPlan, &RuntimeCatalog<'_>),
    store: &PgStore,
    (control, endpoint): (&ControlStore, &Endpoint),
    options: RunnerOptions,
    abort: CancellationToken,
) -> Result<ServiceSummary> {
    if !matches!(options.resume, inventory_sweep::ResumeMode::IfPresent) {
        return Err(Error::Invalid("warm service requires if-present resume"));
    }
    let shard = options.shard;
    let inner_options = RunnerOptions {
        collect_aws_limits: false,
        ..options
    };
    let runner = PgRunner::new(plan, catalog, store, inner_options)
        .await
        .map_err(|_| Error::Invalid("fleet runner initialization"))?;
    let lease = monitor::bounded(control, control.acquire()).await?;
    let signals = ServerSignals::default();
    let server = bind_server(endpoint, control, &lease, &signals).await?;
    let context = ServiceContext {
        store: control,
        lease: &lease,
        signals: &signals,
        abort: &abort,
    };
    let mut tasks = JoinSet::new();
    spawn_service_tasks(&mut tasks, server, &context);
    tracing::info!(
        service = control.name().as_str(),
        epoch = lease.epoch(),
        "warm fleet worker ready"
    );
    let result = execution::jobs(plan, shard, &runner, &context).await;
    signals.draining.cancel();
    signals.stop.cancel();
    let stopped = monitor::join_all(&mut tasks).await;
    let released = monitor::bounded(control, control.release(&lease)).await;
    stopped?;
    released?;
    result
}

async fn bind_server(
    endpoint: &Endpoint,
    control: &ControlStore,
    lease: &Lease,
    signals: &ServerSignals,
) -> Result<Server> {
    match Server::bind_endpoint(endpoint, control.clone(), lease.clone(), signals.clone()).await {
        Ok(server) => Ok(server),
        Err(error) => {
            let released = monitor::bounded(control, control.release(lease)).await;
            if let Err(release) = released {
                tracing::warn!(code = release.code(), "release after socket failure");
            }
            Err(error)
        }
    }
}

fn spawn_service_tasks(
    tasks: &mut JoinSet<Result<()>>,
    server: Server,
    context: &ServiceContext<'_>,
) {
    let ServiceContext {
        store: control,
        lease,
        signals,
        abort,
    } = *context;
    tasks.spawn(monitor::guarded(
        abort.clone(),
        signals.draining.clone(),
        server.run(),
    ));
    let control_copy = control.clone();
    let lease_copy = lease.clone();
    let signals_copy = signals.clone();
    let abort_copy = abort.clone();
    tasks.spawn(async move {
        monitor::guarded(
            abort_copy.clone(),
            signals_copy.draining.clone(),
            monitor::lease(&control_copy, &lease_copy, &signals_copy, &abort_copy),
        )
        .await
    });
}
