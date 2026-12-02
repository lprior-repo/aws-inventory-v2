mod args;
mod credentials;
mod load;
mod receipt;

use super::ProbeError;
use args::Args;
use credentials::EnvironmentCredentials;
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::RegionId};
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
use inventory_sdk_runtime::{Context, ContextOptions, HttpClientOptions, shared_http_client};
use inventory_sweep::CredentialSource;
use std::{
    process::ExitCode,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

pub async fn command(arguments: &[String]) -> ExitCode {
    match execute(arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(arguments: &[String]) -> Result<(), ProbeError> {
    let args = Args::parse(arguments)?;
    let credentials = EnvironmentCredentials::load(args.region.clone())?;
    let region = RegionId::parse(&args.region)?;
    let (bytes, ca_bundle) =
        tokio::task::spawn_blocking(move || load::load(&args.catalog, &args.ca_bundle)).await??;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let http_client = shared_http_client(HttpClientOptions {
        extra_ca_pem: Some(ca_bundle),
        connect_timeout: Duration::from_secs(10),
        max_connections: 4_096,
        pool_idle_timeout: Some(Duration::from_secs(55)),
        max_idle_per_host: 64,
        ..HttpClientOptions::default()
    })?;
    let context = Context::new(
        ContextOptions {
            region: aws_types::region::Region::new(args.region.clone()),
            endpoint_url: Some(args.endpoint.clone()),
            credentials_provider: credentials.credentials_provider(),
            credential_scope: "harness-probe".into(),
            timeout: Duration::from_secs(30),
            max_body_bytes: 8 * 1024 * 1024,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(http_client),
        },
        credentials.sdk_config(),
    )
    .await?;
    let executor = executor()?;
    let probe = super::Probe {
        catalog: &catalog,
        context: &context,
        executor: &executor,
        region: &region,
        endpoint: &args.endpoint,
        services: &args.services,
    };
    if let Some(when) = &args.compared_at {
        let (report, overlays) = probe.compare(&args.pairs, when).await?;
        return receipt::publish(args.report, report, Some(overlays)).await;
    }
    let started = Instant::now();
    let report = probe.run(args.child_samples).await?;
    receipt::publish(args.report, report.text, None).await?;
    eprintln!(
        "probe wall time: roots {:.3}s, full {:.3}s",
        report.root_wall.as_secs_f64(),
        started.elapsed().as_secs_f64(),
    );
    if let Some(error) = report.child_error {
        return Err(ProbeError::ChildSchedule(error));
    }
    Ok(())
}

fn executor() -> Result<ApiExecutor, ProbeError> {
    Ok(ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        ..ExecutorConfig::default()
    })?)
}
