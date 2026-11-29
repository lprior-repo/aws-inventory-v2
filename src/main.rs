#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod catalog;
mod cli;
mod command_output;
use command_output::{CommandOutput, execute, output};
mod fleet_command;
mod graph_rebuild;
mod models_catalog;
mod postgres_store_config;
mod read_command;
mod serve_command;
#[cfg(test)]
mod serve_tests;
mod sql_command;
mod sweep_command;
mod tag_sources;

#[cfg(feature = "aws")]
use anyhow::Context;
use anyhow::Result;
use cli::Command;
use serde_json::Value;
use std::process::ExitCode;

fn main() -> ExitCode {
    match models_catalog::run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("aws-inventory: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn dispatch(command: Command) -> Result<CommandOutput> {
    match command {
        Command::Sql(options) => sql_command::execute(options.database, options.sql, options.limit)
            .await
            .map(CommandOutput::Text),
        Command::Sweep(options) => sweep_command::run(options).await.map(CommandOutput::Native),
        Command::Fleet { command } => fleet_command::run(command).await.map(CommandOutput::Native),
        Command::Read { command } => read_command::run(command).await.map(CommandOutput::Native),
        Command::Serve(options) => serve_command::run(options).await.map(CommandOutput::Native),
        Command::Catalog {
            tag_sources: true, ..
        } => tag_sources::report().map(CommandOutput::Json),
        Command::Catalog { .. } => models_catalog::render().map(CommandOutput::Text),
        Command::Discover(options) => run_discovery(options).await.map(CommandOutput::Json),
        Command::RebuildGraph {
            database,
            catalog,
            graph_url,
            graph_name,
        } => graph_rebuild::run(&database, &catalog, &graph_url, &graph_name)
            .await
            .map(CommandOutput::Json),
    }
}

#[cfg(feature = "aws")]
#[tracing::instrument(skip_all)]
async fn run_discovery(options: cli::DiscoverArgs) -> Result<Value> {
    use inventory_aws::discovery::{DiscoveryOptions, discover};
    use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
    let source_default =
        !(options.organization || options.config_aggregators || options.resource_explorer);
    let request = DiscoveryOptions {
        profile: options.profile,
        region: options.region,
        organization: options.organization,
        hierarchy: options.hierarchy,
        config_aggregators: options.config_aggregators || source_default,
        resource_explorer: options.resource_explorer || source_default,
        max_pages: options.max_pages,
        page_size: options.page_size,
    };
    let executor = std::sync::Arc::new(ApiExecutor::new(ExecutorConfig::default())?);
    let work = discover(request, std::sync::Arc::clone(&executor));
    tokio::pin!(work);
    let (report, cancelled) = tokio::select! {
        result=&mut work=>(result?,false),
        signal=tokio::signal::ctrl_c()=>{
            executor.cancel();signal?;
            match work.await {
                Ok(report)=>(report,true),
                Err(error)=>return Ok(serde_json::json!({"status":"cancelled","complete":false,"error":error.to_string(),"api":executor.stats()})),
            }
        }
    };
    let complete = report.complete;
    let mut result = serde_json::to_value(report)?;
    let object = result
        .as_object_mut()
        .context("discovery report must be an object")?;
    object.insert(
        "status".into(),
        serde_json::json!(if cancelled {
            "cancelled"
        } else if complete {
            "complete"
        } else {
            "partial"
        }),
    );
    object.insert("api".into(), serde_json::to_value(executor.stats())?);
    Ok(result)
}

#[cfg(not(feature = "aws"))]
fn run_discovery(_options: cli::DiscoverArgs) -> std::future::Ready<Result<Value>> {
    std::future::ready(Err(anyhow::anyhow!(
        "discovery requires an AWS-enabled build"
    )))
}
