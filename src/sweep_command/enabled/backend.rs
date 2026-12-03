#[cfg(test)]
mod tests;

use super::{SweepArgs, finish};
use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_sweep_config_from_env};
use anyhow::{Result, ensure};
use inventory_aws::model_credentials::ProfileCredentials;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{DatabaseUrl, PgStore, SchemaRegistry};
use inventory_sweep::SweepConfig;

pub(super) async fn run(options: &SweepArgs) -> Result<std::process::ExitCode> {
    let cli_started = std::time::Instant::now();
    let bytes = read_catalog(&options.catalog)?;
    let full_catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let selected = if options.services.is_empty() {
        None
    } else {
        match RuntimeCatalog::from_bytes(&bytes)?.select_services(&options.services) {
            Ok(catalog) => Some(catalog),
            Err(error) => {
                eprintln!("invalid --service: {error}");
                return Ok(std::process::ExitCode::from(2));
            }
        }
    };
    let catalog = match &selected {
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
    let summary = crate::sweep_command::control::run(
        catalog,
        store,
        config(options, catalog_loaded_ms, phase_origin),
        credentials,
    )
    .await?;
    finish(store, options, summary).await
}

async fn probe_postgres(
    options: &SweepArgs,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Option<PgStore>> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_sweep_config_from_env(options.database_max_connections)?;
    Ok(PgStore::is_ready(&url, config, catalog).await?)
}

async fn create_postgres(options: &SweepArgs, catalog: &RuntimeCatalog<'_>) -> Result<PgStore> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_sweep_config_from_env(options.database_max_connections)?;
    ensure!(!options.resume, "cannot resume a missing inventory schema");
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    Ok(PgStore::create(&url, registry, config).await?)
}

#[cfg(test)]
async fn open_postgres(options: &SweepArgs, catalog: &RuntimeCatalog<'_>) -> Result<PgStore> {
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
