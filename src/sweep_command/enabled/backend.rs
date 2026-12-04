#[cfg(test)]
mod tests;

use super::{SweepArgs, finish};
use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_sweep_config_from_env};
use anyhow::{Result, ensure};
use inventory_aws::model_credentials::ProfileCredentials;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{CompleteCatalog, DatabaseUrl, PgStore, SchemaRegistry};
#[cfg(feature = "memory-shadow")]
use inventory_engine::inventory::{MemorySweep, MemorySweepLimits, StageLimits};
use inventory_sweep::SweepConfig;

pub(super) async fn run(options: &SweepArgs) -> Result<std::process::ExitCode> {
    let cli_started = std::time::Instant::now();
    let bytes = read_catalog(&options.catalog)?;
    let full_catalog = CompleteCatalog::from_bytes(&bytes)?;
    let selected = if options.services.is_empty() {
        None
    } else {
        match full_catalog.clone().select_services(&options.services) {
            Ok(catalog) => Some(catalog),
            Err(error) => {
                eprintln!("invalid --service: {error}");
                return Ok(std::process::ExitCode::from(2));
            }
        }
    };
    let catalog: &RuntimeCatalog<'_> = match &selected {
        Some(catalog) => catalog,
        None => &full_catalog,
    };
    let catalog_loaded_ms = elapsed_millis(cli_started);
    let (ready_store, credentials) =
        tokio::try_join!(probe_postgres(options, &full_catalog), async {
            Ok::<_, anyhow::Error>(
                ProfileCredentials::load(options.profile.as_deref(), options.region.as_deref())
                    .await?,
            )
        })?;
    let store = match ready_store {
        Some(store) => open_current(store, &full_catalog).await?,
        None => create_postgres(options, &full_catalog).await?,
    };
    let result = collect(
        &store,
        options,
        catalog,
        &credentials,
        catalog_loaded_ms,
        cli_started,
    )
    .await;
    store.close().await;
    result
}

fn elapsed_millis(started: std::time::Instant) -> u64 {
    let elapsed = started.elapsed();
    elapsed
        .as_secs()
        .saturating_mul(1_000)
        .saturating_add(u64::from(elapsed.subsec_millis()))
}

async fn collect(
    store: &PgStore,
    options: &SweepArgs,
    catalog: &RuntimeCatalog<'_>,
    credentials: &ProfileCredentials,
    catalog_loaded_ms: u64,
    phase_origin: std::time::Instant,
) -> Result<std::process::ExitCode> {
    #[cfg(feature = "memory-shadow")]
    if options.memory_shadow {
        return collect_memory_shadow(
            store,
            options,
            catalog,
            credentials,
            catalog_loaded_ms,
            phase_origin,
        )
        .await;
    }
    let summary = crate::sweep_command::control::run(
        catalog,
        store,
        config(options, catalog_loaded_ms, phase_origin),
        credentials,
    )
    .await?;
    finish(store, options, summary, None).await
}

#[cfg(feature = "memory-shadow")]
async fn collect_memory_shadow(
    store: &PgStore,
    options: &SweepArgs,
    catalog: &RuntimeCatalog<'_>,
    credentials: &ProfileCredentials,
    catalog_loaded_ms: u64,
    phase_origin: std::time::Instant,
) -> Result<std::process::ExitCode> {
    use inventory_engine::inventory::ProjectionState;

    let config = config(options, catalog_loaded_ms, phase_origin);
    ensure!(!config.resume && config.slice_timeout_secs.is_none());
    let account = inventory_sweep::resolve_account(catalog, &config, credentials).await?;
    store.validate_memory_shadow_account(&account).await?;
    let limits = memory_shadow_limits(options)?;
    let control = inventory_sweep::SweepControl::default();
    let memory = MemorySweep::new(
        account,
        store.registry().clone(),
        limits,
        control.cancel.clone(),
    );
    let run = crate::sweep_command::control::run_fresh_memory(
        catalog,
        &memory,
        config,
        credentials,
        control,
    )
    .await?;
    if run.cancellation.is_cancelled() {
        run.finish().await?;
        anyhow::bail!("memory shadow cancelled before durable publication");
    }
    let mut summary = run.summary.clone();
    if !summary
        .outcomes
        .is_collection_complete(summary.work_remaining)
    {
        run.finish().await?;
        eprintln!("memory_shadow_collection=incomplete durable_publication=not_started");
        return super::report(
            options,
            summary,
            false,
            &ProjectionState {
                pending: 0,
                rebuild_required: false,
            },
            None,
        );
    }

    let volatile_final_commit_ms = summary
        .metrics
        .phase_timing
        .and_then(|timing| timing.final_commit_ms);
    eprintln!(
        "memory_shadow_collection=volatile_complete volatile_final_commit_ms={} durable_publication=pending",
        volatile_final_commit_ms
            .map_or_else(|| "unavailable".to_owned(), |value| value.to_string())
    );
    let trace = match memory.freeze() {
        Ok(trace) => trace,
        Err(error) => {
            run.finish().await?;
            return Err(error.into());
        }
    };
    let rows = trace.summary().resources_observed;
    let publish_started = std::time::Instant::now();
    let publication = store
        .publish_memory_shadow_with_cancel(trace, &run.cancellation)
        .await;
    let interrupt_pending_at_ack = run.cancellation.is_cancelled();
    run.finish().await?;
    let stats = publication?;
    let resource_writes = stats
        .resources_inserted
        .checked_add(stats.resources_changed)
        .and_then(|count| count.checked_add(stats.resources_deleted))
        .ok_or_else(|| anyhow::anyhow!("memory shadow resource write count overflow"))?;
    let publish_ms = u64::try_from(publish_started.elapsed().as_millis())
        .map_err(|_| anyhow::anyhow!("memory shadow publication duration overflow"))?;
    if let Some(timing) = summary.metrics.phase_timing.as_mut() {
        let final_commit_ms = elapsed_millis(phase_origin);
        timing.final_commit_ms = Some(final_commit_ms);
        timing.exit_ms = final_commit_ms;
    }
    eprintln!(
        "memory_shadow_publication=durable_complete publish_ms={publish_ms} interrupt_pending_at_ack={interrupt_pending_at_ack}"
    );
    summary.rows = rows;
    summary.resource_writes = resource_writes;
    finish(store, options, summary, Some("on")).await
}

#[cfg(feature = "memory-shadow")]
fn memory_shadow_limits(options: &SweepArgs) -> Result<MemorySweepLimits> {
    use std::num::NonZeroUsize;

    let items = NonZeroUsize::new(options.memory_shadow_max_items)
        .ok_or_else(|| anyhow::anyhow!("memory shadow item bound must be positive"))?;
    let bytes = NonZeroUsize::new(options.memory_shadow_max_bytes / 3)
        .ok_or_else(|| anyhow::anyhow!("memory shadow payload bound must be positive"))?;
    Ok(MemorySweepLimits {
        queue_scopes: items,
        queue_tokens: items,
        queue_bytes: bytes,
        stage: StageLimits {
            items,
            payload_bytes: bytes,
        },
        seed_items: items,
        seed_bytes: bytes,
    })
}

async fn probe_postgres(
    options: &SweepArgs,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Option<PgStore>> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_sweep_config_from_env(options.database_max_connections)?;
    Ok(PgStore::is_ready(&url, config, catalog).await?)
}

async fn create_postgres(options: &SweepArgs, catalog: &CompleteCatalog<'_>) -> Result<PgStore> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_sweep_config_from_env(options.database_max_connections)?;
    ensure!(!options.resume, "cannot resume a missing inventory schema");
    let registry = SchemaRegistry::from_complete(catalog)?;
    Ok(PgStore::create(&url, registry, config).await?)
}

#[cfg(test)]
async fn open_postgres(options: &SweepArgs, catalog: &CompleteCatalog<'_>) -> Result<PgStore> {
    match probe_postgres(options, catalog).await? {
        Some(store) => open_current(store, catalog).await,
        None => create_postgres(options, catalog).await,
    }
}

fn config(
    options: &SweepArgs,
    catalog_loaded_ms: u64,
    phase_origin: std::time::Instant,
) -> SweepConfig {
    SweepConfig {
        region: options.region.clone(),
        max_pages: options.max_pages,
        account_execution_workers: inventory_fleet_core::resolve_account_workers(
            options.account_execution_workers,
            inventory_fleet_core::machine_parallelism(),
        ),
        resume: options.resume,
        endpoint: options.endpoint.clone(),
        ca_bundle: options.ca_bundle.clone(),
        idle_timeout: options
            .idle_timeout_ms
            .map(std::time::Duration::from_millis),
        pool_idle_per_host: options.pool_idle_per_host,
        slice_timeout_secs: (options.slice_timeout > 0).then_some(options.slice_timeout),
        max_page_size: options.max_page_size,
        catalog_loaded_ms,
        phase_origin: Some(phase_origin),
    }
}
