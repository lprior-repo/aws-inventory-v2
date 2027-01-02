use super::{
    Arc, CancellationToken, CompleteCatalog, Context, DatabaseUrl, ExitCode, FleetPlan,
    FleetResume, Host, PgStore, Result, ResumeMode, RunnerOptions, RuntimeCatalog, Shard, Writer,
    ensure, read_bounded, read_catalog, read_plan, selected_catalog,
};
use crate::cli::FleetDaemonArgs;
use inventory_control::{Contract, ControlStore, Options, OptionsSpec, ServiceName};

pub(crate) async fn daemon(options: FleetDaemonArgs) -> Result<ExitCode> {
    ensure!(
        matches!(options.run.resume, FleetResume::IfPresent),
        "warm daemon requires --resume if-present"
    );
    let signal = crate::signal_watcher::shutdown_watch()?;
    let plan = read_plan(&options.run.input.plan, &Host::probe())?;
    let shard = Shard::new(options.run.input.shard_index, options.run.input.shard_count)?;
    let bytes = read_catalog(&options.run.input.catalog)?;
    let full_catalog = CompleteCatalog::from_bytes(&bytes)?;
    let selected = selected_catalog(&full_catalog, plan.services())?;
    let catalog: &RuntimeCatalog<'_> = match &selected {
        Some(catalog) => catalog,
        None => &full_catalog,
    };
    let value = std::env::var(&options.run.database_env)
        .with_context(|| format!("set {} to the PostgreSQL URL", options.run.database_env))?;
    let url = DatabaseUrl::parse(&value)?;
    let store = Arc::new(super::open_store(&url, &full_catalog, &options.run).await?);
    let grace =
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds));
    let abort = CancellationToken::new();
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        &abort,
        signal,
        |error| tracing::warn!(%error, "daemon signal watcher failed"),
    );
    let result = async {
        super::validate_store_catalog(&store, &full_catalog, &options.run, &abort).await?;
        let context = FleetContext {
            plan: &plan,
            catalog,
            store: &store,
        };
        serve(&context, shard, &value, &options, &abort).await
    }
    .await;
    let closed = super::close_store(store, grace).await;
    let settled = crate::command_output::settle(result, closed);
    crate::command_output::settle(
        settled,
        watcher.finish("joining daemon signal watcher").await,
    )
}

struct FleetContext<'a, 'catalog> {
    plan: &'a FleetPlan,
    catalog: &'a RuntimeCatalog<'catalog>,
    store: &'a Arc<PgStore>,
}

async fn serve(
    context: &FleetContext<'_, '_>,
    shard: Shard,
    url: &str,
    options: &FleetDaemonArgs,
    abort: &CancellationToken,
) -> Result<ExitCode> {
    let plan = context.plan;
    let catalog = context.catalog;
    let store = context.store;
    let endpoint = super::super::control::endpoint(&options.endpoint)?;
    let name = ServiceName::parse(&options.service_name)?;
    let spec: OptionsSpec = match &options.control_options {
        Some(path) => {
            let bytes = read_bounded(path, 65_536)?;
            toml::from_str(std::str::from_utf8(&bytes)?)?
        }
        None => OptionsSpec::default(),
    };
    let contract = Contract::new(
        plan.fingerprint(),
        catalog.source_digest(),
        shard.index(),
        shard.count(),
    )?;
    let retained = usize::try_from(options.retain_target_credentials)?;
    let quota_state_entries = usize::try_from(options.run.quota_state_entries)?;
    let control = ControlStore::open(url, name, contract, Options::new(spec)?).await?;
    let writer = match super::start_writer(store, &options.run) {
        Ok(writer) => writer,
        Err(error) => {
            control.close().await;
            return Err(error);
        }
    };
    let handle = writer.as_ref().map(Writer::handle);
    let result = inventory_fleet::service::run(
        plan,
        catalog,
        store,
        control,
        &endpoint,
        RunnerOptions {
            resume: ResumeMode::IfPresent,
            shard,
            endpoint: options.run.endpoint.clone(),
            ca_bundle: options.run.ca_bundle.clone(),
            retain_target_credentials: retained,
            writer: handle,
            quota_state_entries,
            collect_aws_limits: false,
        },
        abort.clone(),
    )
    .await;
    let drained = super::drain_writer(
        writer,
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds)),
    )
    .await;
    let mut summary = result?;
    summary.writer = drained?;
    crate::command_output::write_report(&summary)?;
    Ok(if abort.is_cancelled() {
        ExitCode::from(130)
    } else {
        ExitCode::SUCCESS
    })
}
