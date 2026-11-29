use super::*;
use crate::cli::FleetDaemonArgs;
use inventory_control::{Contract, ControlStore, Options, OptionsSpec, ServiceName};
use sha2::{Digest, Sha256};

pub(crate) async fn daemon(options: FleetDaemonArgs) -> Result<ExitCode> {
    ensure!(
        matches!(options.run.resume, FleetResume::IfPresent),
        "warm daemon requires --resume if-present"
    );
    let plan = read_plan(&options.run.input.plan)?;
    let shard = Shard::new(options.run.input.shard_index, options.run.input.shard_count)?;
    let bytes = read_bounded(
        &options.run.input.catalog,
        inventory_core::catalog::MAX_CATALOG_BYTES,
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?.select_services(plan.services())?;
    let value = std::env::var(&options.run.database_env)
        .with_context(|| format!("set {} to the PostgreSQL URL", options.run.database_env))?;
    let url = DatabaseUrl::parse(&value)?;
    let store = Arc::new(super::open_store(&url, &catalog, &options.run).await?);
    let grace =
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds));
    let result = serve(&plan, &catalog, &store, shard, &value, options).await;
    let closed = super::close_store(store, grace).await;
    let code = result?;
    closed?;
    Ok(code)
}

async fn serve(
    plan: &FleetPlan,
    catalog: &RuntimeCatalog<'_>,
    store: &Arc<PgStore>,
    shard: Shard,
    url: &str,
    options: FleetDaemonArgs,
) -> Result<ExitCode> {
    store.validate_catalog(catalog.raw_bytes()).await?;
    let endpoint = super::super::control::endpoint(&options.endpoint)?;
    let name = ServiceName::parse(&options.service_name)?;
    let spec: OptionsSpec = match options.control_options {
        Some(path) => serde_json::from_slice(&read_bounded(&path, 65_536)?)?,
        None => OptionsSpec::default(),
    };
    let hash: [u8; 32] = Sha256::digest(catalog.raw_bytes()).into();
    let contract = Contract::new(plan.fingerprint(), &hash, shard.index(), shard.count())?;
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
    let abort = CancellationToken::new();
    let done = CancellationToken::new();
    let mut tasks = tokio::task::JoinSet::new();
    let signal_abort = abort.clone();
    let signal_done = done.clone();
    tasks.spawn(async move {
        tokio::select! {biased;()=signal_done.cancelled()=>{},result=super::shutdown_signal()=>{if let Err(error)=result{tracing::warn!(%error,"daemon signal watcher failed");}signal_abort.cancel();}}
    });
    let result = inventory_fleet::service::run(
        plan,
        catalog,
        store,
        control,
        &endpoint,
        RunnerOptions {
            resume: ResumeMode::IfPresent,
            shard,
            endpoint: options.run.endpoint,
            ca_bundle: options.run.ca_bundle,
            retain_target_credentials: retained,
            writer: handle,
            quota_state_entries,
        },
        abort.clone(),
    )
    .await;
    let drained = super::drain_writer(
        writer,
        std::time::Duration::from_secs(u64::from(plan.budget().spec().shutdown_grace_seconds)),
    )
    .await;
    done.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined.context("joining daemon signal watcher")?;
    }
    let mut summary = result?;
    summary.writer = drained?;
    super::super::write_json(&summary)?;
    Ok(if abort.is_cancelled() {
        ExitCode::from(130)
    } else {
        ExitCode::SUCCESS
    })
}
