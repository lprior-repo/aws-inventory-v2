mod plan;
mod render;

use crate::{catalog, cli::SqlArgs, signal_watcher};
use anyhow::Context;
use inventory_assessment::{
    history::h05::HistoryIndex,
    query::{q03, q06},
    snapshot::SnapshotIdentity,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};
use tokio_util::sync::CancellationToken;

pub(super) fn requested(options: &SqlArgs) -> bool {
    plan::requested(options)
}

pub(super) async fn execute(options: SqlArgs) -> anyhow::Result<(String, ExitCode)> {
    let required = plan::validate_required_args(&options)?;
    let cancel = CancellationToken::new();
    let watcher = signal_watcher::SignalWatcher::spawn(
        &cancel,
        signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "as-of SQL signal watcher failed"),
    );
    let result = run_local(&options, required, &cancel).await;
    let joined = watcher.finish("joining as-of SQL signal watcher").await;
    joined?;
    result
}

async fn run_local(
    options: &SqlArgs,
    required: plan::RequiredArgs<'_>,
    cancel: &CancellationToken,
) -> anyhow::Result<(String, ExitCode)> {
    let query_plan = plan::prepare_local_query(options)?;
    let catalog_bytes = catalog::read_catalog(query_plan.catalog_path)?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(query_plan.partition, &runtime_catalog);
    let paths = selected_snapshot_paths(required.history_dir)?;
    let history = build_history(&identity, &paths, options.timezone_offset_seconds)?;
    let result = q06::execute_sql_as_of(
        &history,
        &identity,
        required.as_of_local_ms,
        &runtime_catalog,
        query_plan.scope,
        query_plan.sql,
        q06::SqlAsOfQueryOptions {
            ast_limits: q03::AstLimits::default(),
            budget: query_plan.budget,
            cancel,
        },
    )
    .await?;
    render::render_local_result(result)
}

pub(super) fn selected_snapshot_paths(directory: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(directory).with_context(|| {
        format!(
            "reading caller-selected local history directory {}",
            directory.display()
        )
    })?;
    plan::select_snapshot_paths(entries.filter_map(|entry| {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => return Some(Err(e)),
        };
        match entry.file_type() {
            Ok(kind) if kind.is_file() => Some(Ok(entry.path())),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        }
    }))
}

pub(super) fn build_history(
    identity: &SnapshotIdentity<'_>,
    paths: &[PathBuf],
    timezone_offset_seconds: i32,
) -> anyhow::Result<HistoryIndex> {
    let inputs = plan::history_file_inputs(paths)?;
    let policy = plan::history_policy(timezone_offset_seconds)?;
    HistoryIndex::build(identity, policy, &inputs).map_err(Into::into)
}
