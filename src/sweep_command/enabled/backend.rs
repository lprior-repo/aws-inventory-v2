#[cfg(test)]
mod tests;

use super::{SweepArgs, finish};
use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_config_from_env};
use anyhow::{Result, ensure};
use inventory_aws::model_credentials::ProfileCredentials;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{DatabaseUrl, PgStore, SchemaRegistry};
use inventory_sweep::SweepConfig;

pub(super) async fn run(options: &SweepArgs) -> Result<std::process::ExitCode> {
    let bytes = read_catalog(&options.catalog)?;
    let catalog = match RuntimeCatalog::from_bytes(&bytes)?.select_services(&options.services) {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("invalid --service: {error}");
            return Ok(std::process::ExitCode::from(2));
        }
    };
    let store = open_postgres(options, &catalog).await?;
    let result = collect(&store, options, &catalog).await;
    store.close().await;
    result
}

async fn collect(
    store: &PgStore,
    options: &SweepArgs,
    catalog: &RuntimeCatalog<'_>,
) -> Result<std::process::ExitCode> {
    let credentials =
        ProfileCredentials::load(options.profile.as_deref(), options.region.as_deref()).await?;
    let summary =
        crate::sweep_command::control::run(catalog, store, config(options), &credentials).await?;
    finish(store, options, summary).await
}

async fn open_postgres(options: &SweepArgs, catalog: &RuntimeCatalog<'_>) -> Result<PgStore> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_config_from_env()?;
    if PgStore::is_ready(&url, config).await? {
        return open_current(&url, config, catalog.raw_bytes()).await;
    }
    ensure!(!options.resume, "cannot resume a missing inventory schema");
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    Ok(PgStore::create(&url, registry, config).await?)
}

fn config(options: &SweepArgs) -> SweepConfig {
    SweepConfig {
        region: options.region.clone(),
        max_pages: options.max_pages,
        concurrency: options.concurrency,
        account_execution_workers: usize::from(options.account_execution_workers),
        resume: options.resume,
        endpoint: options.endpoint.clone(),
        ca_bundle: options.ca_bundle.clone(),
        idle_timeout: options
            .idle_timeout_ms
            .map(std::time::Duration::from_millis),
        pool_idle_per_host: options.pool_idle_per_host,
        slice_timeout_secs: (options.slice_timeout > 0).then_some(options.slice_timeout),
        max_rps: options
            .max_rps_milli
            .filter(|rate| rate.is_multiple_of(1_000))
            .map(|rate| rate / 1_000),
        max_rps_milli: options
            .max_rps_milli
            .filter(|rate| !rate.is_multiple_of(1_000)),
        max_page_size: options.max_page_size,
        initial_rps: options.initial_rps,
        per_bucket_concurrency: options.per_bucket_concurrency.map(usize::from),
    }
}
