#![forbid(unsafe_code)]
#![deny(unused_must_use)]

#[cfg(test)]
mod json_test;

mod analysis;
mod architecture;
mod catalog;
mod cli;
mod command_output;
use command_output::{CommandOutput, execute, output};
mod coverage;
mod delivery;
mod demo;
mod fleet_command;
mod graph_rebuild;
mod jobs;
mod models_catalog;
mod plan;
#[cfg(feature = "sweep")]
mod postgres_store_config;
mod read_command;
mod report;
#[cfg(feature = "aws")]
mod scan;
mod serve_command;
#[cfg(test)]
mod serve_tests;
mod sql_command;
mod sweep_command;
mod tag_mapping;
mod tag_sources;
mod targets;

use anyhow::{Context, Result};
use cli::{Command, InspectionCommand};
use futures_util::future::BoxFuture;
use inventory_engine::{graph, store::Store};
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

fn dispatch(command: Command) -> BoxFuture<'static, Result<CommandOutput>> {
    let legacy: BoxFuture<'static, Result<Value>> = match command {
        Command::Sql(options) => return sql_command::run_sql(options),
        Command::Sweep(options) => return native(sweep_command::run(options)),
        Command::Fleet { command } => return native(fleet_command::run(command)),
        Command::Read { command } => return native(read_command::run(command)),
        Command::Serve(options) => return native(serve_command::run(options)),
        Command::Catalog {
            tag_sources: true, ..
        } => Box::pin(std::future::ready(tag_sources::report())),
        Command::TagMapping { command } => Box::pin(tag_mapping::execute(command)),
        Command::Catalog { .. } => Box::pin(std::future::ready(plan::full_catalog())),
        Command::Coverage {
            service,
            type_name,
            unselected,
            limit,
        } => Box::pin(std::future::ready(coverage::report(
            service.as_deref(),
            type_name.as_deref(),
            unselected,
            limit,
        ))),
        Command::Plan(options) => Box::pin(std::future::ready(plan_command(options))),
        Command::Demo { db } => Box::pin(demo::create(db)),
        Command::Ingest { db, input, scan_id } => Box::pin(demo::ingest(db, input, scan_id)),
        Command::Export(options) => Box::pin(delivery::export_command(options)),
        Command::Deliver(options) => Box::pin(delivery::command(options)),
        Command::Query { db, sql, limit } => Box::pin(query(db, sql, limit)),
        Command::Inspection(command) => Box::pin(inspect(command)),
        Command::Discover(options) => Box::pin(run_discovery(options)),
        Command::Job { command } => Box::pin(jobs::execute(command)),
        Command::GraphExport {
            db,
            scan_id,
            graph,
            output,
            allow_partial,
        } => Box::pin(export_graph(db, scan_id, graph, output, allow_partial)),
        Command::GraphPush {
            input,
            checkpoint,
            url_env,
            attempts,
        } => Box::pin(push_graph(input, checkpoint, url_env, attempts)),
        Command::RebuildGraph {
            database,
            catalog,
            graph_url,
            graph_name,
        } => Box::pin(graph_rebuild::run(database, catalog, graph_url, graph_name)),
        Command::Scan(options) => Box::pin(run_scan(options)),
    };
    Box::pin(async move { legacy.await.map(CommandOutput::Legacy) })
}

fn native(
    command: impl Future<Output = Result<ExitCode>> + Send + 'static,
) -> BoxFuture<'static, Result<CommandOutput>> {
    Box::pin(async move { command.await.map(CommandOutput::Native) })
}

async fn inspect(command: InspectionCommand) -> Result<Value> {
    match command {
        InspectionCommand::Report { db, scan_id } => report::report(db, scan_id).await,
        InspectionCommand::Architecture { db, scan_id, limit } => {
            architecture::report(db, scan_id, limit).await
        }
        InspectionCommand::Diff {
            db,
            before,
            after,
            limit,
            max_items,
        } => analysis::diff(db, before, after, limit, max_items).await,
        InspectionCommand::Neighbors {
            db,
            scan_id,
            resource_id,
            traversal,
        } => analysis::neighborhood(db, scan_id, resource_id, traversal.into()).await,
        InspectionCommand::Path {
            db,
            scan_id,
            from,
            to,
            traversal,
        } => analysis::path(db, scan_id, from, to, traversal.into()).await,
        InspectionCommand::Findings { db, scan_id, limit } => {
            analysis::findings(db, scan_id, limit).await
        }
    }
}

fn plan_command(options: cli::PlanArgs) -> Result<Value> {
    let selection = options.selection()?;
    plan::create(options, &selection)
}

#[tracing::instrument(skip_all)]
async fn query(db: std::path::PathBuf, sql: String, limit: usize) -> Result<Value> {
    require_database(&db)?;
    let store = Store::open(db).await?;
    let result = store.query(&sql, limit).await;
    store.close().await;
    Ok(result?)
}

#[tracing::instrument(skip_all)]
async fn export_graph(
    db: std::path::PathBuf,
    scan_id: String,
    name: String,
    output: std::path::PathBuf,
    allow_partial: bool,
) -> Result<Value> {
    require_database(&db)?;
    let store = Store::open(db).await?;
    let result = export_open_store(&store, &scan_id, &name, &output, allow_partial).await;
    store.close().await;
    result
}

#[tracing::instrument(skip_all)]
async fn export_open_store(
    store: &Store,
    scan_id: &str,
    name: &str,
    output: &std::path::Path,
    allow_partial: bool,
) -> Result<Value> {
    let status = store.scan_status(scan_id).await?;
    anyhow::ensure!(
        allow_partial || status == inventory_core::ScanStatus::Complete,
        "scan is not complete; --allow-partial exports it with its actual status"
    );
    Ok(serde_json::to_value(
        graph::export_snapshot(store, scan_id, name, output).await?,
    )?)
}

#[tracing::instrument(skip_all)]
async fn push_graph(
    input: std::path::PathBuf,
    checkpoint: std::path::PathBuf,
    url_env: String,
    attempts: u32,
) -> Result<Value> {
    let url = std::env::var(&url_env)
        .with_context(|| format!("set {url_env} to the FalkorDB Redis URL"))?;
    let token = tokio_util::sync::CancellationToken::new();
    let work = graph::push_file_with_options(
        input,
        checkpoint,
        &url,
        graph::PushOptions {
            max_attempts: attempts,
            ..graph::PushOptions::default()
        },
        &token,
    );
    let summary = Box::pin(delivery::until_signal(work, &token)).await?;
    let mut result = serde_json::to_value(summary)?;
    result
        .as_object_mut()
        .context("graph push summary must be an object")?
        .insert("status".into(), serde_json::json!("projected"));
    Ok(result)
}

#[cfg(feature = "aws")]
#[tracing::instrument(skip(options))]
async fn run_scan(options: cli::ScanArgs) -> Result<Value> {
    scan::run(options).await
}

#[cfg(not(feature = "aws"))]
#[tracing::instrument(skip(_options))]
fn run_scan(_options: cli::ScanArgs) -> std::future::Ready<Result<Value>> {
    std::future::ready(Err(anyhow::anyhow!(
        "AWS collectors are a compile-time feature: build with cargo build --features aws"
    )))
}

fn require_database(path: &std::path::Path) -> Result<()> {
    anyhow::ensure!(
        path.is_file(),
        "database does not exist: {}",
        path.display()
    );
    Ok(())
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
