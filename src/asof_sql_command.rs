use crate::{catalog, cli::SqlArgs, signal_watcher};
use anyhow::{Context, ensure};
use inventory_assessment::{
    history::h05::{FixedOffset, HistoryFileInput, HistoryIndex, HistoryPolicy, SnapshotId},
    query::{q01, q03, q06},
    snapshot::SnapshotIdentity,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_fleet_core::Partition;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::ExitCode,
};
use tokio_util::sync::CancellationToken;

const DEFAULT_SQL: &str =
    "SELECT account, region, kind, id FROM resources ORDER BY account, region, kind, id";
const DEFAULT_ROWS: usize = 50;
const DEFAULT_HISTORY_CATALOG: &str = "catalog/aws-api.catalog";

pub(super) fn requested(options: &SqlArgs) -> bool {
    options.local_history
        || options.history_dir.is_some()
        || options.as_of_local_ms.is_some()
        || options.timezone_offset_seconds != 0
        || options.history_catalog.is_some()
        || options.account.is_some()
        || options.region.is_some()
}

pub(super) async fn execute(options: SqlArgs) -> anyhow::Result<(String, ExitCode)> {
    ensure!(
        options.local_history,
        "--local-history is required to query caller-selected local snapshots"
    );
    let history_dir = options
        .history_dir
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("--history-dir is required for local as-of SQL"))?;
    let as_of_local_ms = options
        .as_of_local_ms
        .ok_or_else(|| anyhow::anyhow!("--as-of-local-ms is required for local as-of SQL"))?;
    let cancel = CancellationToken::new();
    let watcher = signal_watcher::SignalWatcher::spawn(
        &cancel,
        signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "as-of SQL signal watcher failed"),
    );
    let result = run_local(&options, history_dir, as_of_local_ms, &cancel).await;
    let joined = watcher.finish("joining as-of SQL signal watcher").await;
    crate::command_output::settle(result, joined)
}

async fn run_local(
    options: &SqlArgs,
    history_dir: &Path,
    as_of_local_ms: i64,
    cancel: &CancellationToken,
) -> anyhow::Result<(String, ExitCode)> {
    let catalog_path = options
        .history_catalog
        .as_deref()
        .unwrap_or(Path::new(DEFAULT_HISTORY_CATALOG));
    let catalog_bytes = catalog::read_catalog(catalog_path)?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let partition = match options.partition.as_str() {
        "aws" => Partition::Aws,
        "aws-cn" => Partition::AwsCn,
        "aws-us-gov" => Partition::AwsUsGov,
        _ => anyhow::bail!("invalid partition"),
    };
    let identity = SnapshotIdentity::for_catalog(partition, &runtime_catalog);
    let paths = selected_snapshot_paths(history_dir)?;
    let history = build_history(&identity, &paths, options.timezone_offset_seconds)?;
    let scope = q01::Scope {
        partition: partition.as_str(),
        account: options.account.as_deref(),
        region: options.region.as_deref(),
    };
    ensure!(
        options.limit > 0 && options.limit <= q03::MAX_OUTPUT_ROWS,
        "local SQL row limit must be positive and at most {}",
        q03::MAX_OUTPUT_ROWS
    );
    let budget = q03::QueryBudget {
        max_rows: options.limit,
        max_bytes: inventory_engine::sql::Bounds::default().bytes,
        ..Default::default()
    };
    let sql = match options.sql.as_deref() {
        Some(sql) => sql,
        None => &format!("{DEFAULT_SQL} LIMIT {}", options.limit.min(DEFAULT_ROWS)),
    };
    let result = q06::execute_sql_as_of(
        &history,
        &identity,
        as_of_local_ms,
        &runtime_catalog,
        scope,
        sql,
        q06::SqlAsOfQueryOptions {
            ast_limits: q03::AstLimits::default(),
            budget,
            cancel,
        },
    )
    .await?;
    render_local_result(result)
}

pub(super) fn selected_snapshot_paths(directory: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    paths
        .try_reserve(1)
        .map_err(|_| anyhow::anyhow!("local history allocation failed"))?;
    for entry in std::fs::read_dir(directory).with_context(|| {
        format!(
            "reading caller-selected local history directory {}",
            directory.display()
        )
    })? {
        let entry = entry?;
        if entry.path().extension() != Some(OsStr::new("snap")) {
            continue;
        }
        paths
            .try_reserve(1)
            .map_err(|_| anyhow::anyhow!("local history allocation failed"))?;
        paths.push(entry.path());
        ensure!(
            paths.len() <= inventory_assessment::history::h05::MAX_HISTORY_SNAPSHOTS,
            "caller-selected local history exceeds its snapshot count bound"
        );
    }
    paths.sort_unstable();
    Ok(paths)
}

pub(super) fn build_history(
    identity: &SnapshotIdentity<'_>,
    paths: &[PathBuf],
    timezone_offset_seconds: i32,
) -> anyhow::Result<HistoryIndex> {
    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(paths.len())
        .map_err(|_| anyhow::anyhow!("local history allocation failed"))?;
    for (position, path) in paths.iter().enumerate() {
        let value = u64::try_from(position)
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| anyhow::anyhow!("local snapshot identifier exceeds its bound"))?;
        inputs.push(HistoryFileInput {
            id: SnapshotId::new(value)?,
            path,
        });
    }
    let timezone = FixedOffset::new(timezone_offset_seconds)?;
    let policy = HistoryPolicy::from_utc(timezone, 0)?;
    HistoryIndex::build(identity, policy, &inputs).map_err(Into::into)
}

fn render_local_result(result: q06::AsOfQueryResult) -> anyhow::Result<(String, ExitCode)> {
    let q06::AsOfQueryResult { outcome, source } = result;
    let source = source.ok_or_else(|| match &outcome {
        q03::QueryOutcome::Unavailable(_) => anyhow::anyhow!("no revision at or before the requested time in the caller-selected local file set; this does not establish previous absence, system-wide absence, or retention completeness"),
        q03::QueryOutcome::Cancelled => anyhow::anyhow!("local as-of SQL was cancelled"),
        q03::QueryOutcome::Rejected(error) => anyhow::anyhow!("local as-of SQL rejected: {error}"),
        _ => anyhow::anyhow!("local as-of SQL returned no source provenance"),
    })?;
    let (columns, rows, status) = match outcome {
        q03::QueryOutcome::Complete { columns, rows, .. } => (columns, rows, "complete"),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            ..
        } => {
            let table = render_rows(columns, rows)?;
            return Ok((
                format!(
                    "source_set=caller-selected-local-files complete_generation_roster=false\nlocal_file_id={} snapshot_time_ms={} coverage={:?} query=truncated:{reason:?}\n{}",
                    source.provenance.revision_id,
                    source.provenance.revision_time_ms,
                    source.coverage,
                    table
                ),
                ExitCode::from(2),
            ));
        }
        q03::QueryOutcome::Cancelled => {
            return Err(anyhow::anyhow!("local as-of SQL was cancelled"));
        }
        q03::QueryOutcome::Rejected(error) => {
            return Err(anyhow::anyhow!("local as-of SQL rejected: {error}"));
        }
        q03::QueryOutcome::Unavailable(_) => {
            return Err(anyhow::anyhow!("local as-of SQL has no selected revision"));
        }
    };
    let table = render_rows(columns, rows)?;
    Ok((
        format!(
            "source_set=caller-selected-local-files complete_generation_roster=false\nlocal_file_id={} snapshot_time_ms={} coverage={:?} query={status}\n{}",
            source.provenance.revision_id,
            source.provenance.revision_time_ms,
            source.coverage,
            table
        ),
        ExitCode::SUCCESS,
    ))
}

fn render_rows(columns: Vec<q03::ColumnSchema>, rows: Vec<q03::EvalRow>) -> anyhow::Result<String> {
    let mut rendered_rows = Vec::new();
    rendered_rows
        .try_reserve_exact(rows.len())
        .map_err(|_| anyhow::anyhow!("query output allocation failed"))?;
    for row in rows {
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(row.0.len())
            .map_err(|_| anyhow::anyhow!("query output allocation failed"))?;
        for value in row.0 {
            cells.push(render_scalar(value)?);
        }
        rendered_rows.push(cells);
    }
    let columns = columns.into_iter().map(|column| column.name).collect();
    crate::sql_command::table::render(
        &inventory_engine::sql::SqlResult {
            columns,
            rows: rendered_rows,
        },
        inventory_engine::sql::Bounds::default().bytes,
    )
    .context("rendering local SQL result")
}

fn render_scalar(value: q03::Scalar) -> anyhow::Result<inventory_engine::sql::SqlValue> {
    Ok(match value {
        q03::Scalar::Null => inventory_engine::sql::SqlValue::Null,
        q03::Scalar::Boolean(value) => inventory_engine::sql::SqlValue::Bool(value),
        q03::Scalar::Integer(value) => inventory_engine::sql::SqlValue::Int(value),
        q03::Scalar::Text(value) => inventory_engine::sql::SqlValue::Text(value.to_string()),
        q03::Scalar::TimestampMillis(value) => {
            let micros = u32::try_from(
                value
                    .rem_euclid(1_000)
                    .checked_mul(1_000)
                    .ok_or_else(|| anyhow::anyhow!("timestamp conversion overflow"))?,
            )?;
            inventory_engine::sql::SqlValue::Timestamp {
                seconds: value.div_euclid(1_000),
                micros,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(outcome: q03::QueryOutcome) -> q06::AsOfQueryResult {
        q06::AsOfQueryResult {
            outcome,
            source: Some(q06::AsOfSource {
                provenance: provenance(),
                coverage: q01::ScopeCoverageState::Complete,
            }),
        }
    }

    fn provenance() -> q03::QueryProvenance {
        q03::QueryProvenance {
            revision_id: "rev-1".to_owned(),
            revision_time_ms: 1,
            catalog_digest: [0; 32],
        }
    }

    fn columns() -> Vec<q03::ColumnSchema> {
        vec![q03::ColumnSchema::new("id", q03::ScalarType::Text, false)]
    }

    fn rows() -> Vec<q03::EvalRow> {
        vec![q03::EvalRow(vec![q03::Scalar::Text("i-1".into())])]
    }

    #[test]
    fn truncated_local_result_exits_with_partial_code() {
        let rendered = render_local_result(result(q03::QueryOutcome::Truncated {
            columns: columns(),
            rows: rows(),
            reason: q03::TruncationReason::RowLimit,
            provenance: provenance(),
        }));
        assert!(
            matches!(&rendered, Ok((text, code))
                if text.contains("query=truncated:RowLimit") && *code == ExitCode::from(2)),
            "{rendered:?}"
        );
    }

    #[test]
    fn complete_local_result_exits_successfully() {
        let rendered = render_local_result(result(q03::QueryOutcome::Complete {
            columns: columns(),
            rows: rows(),
            provenance: provenance(),
        }));
        assert!(
            matches!(&rendered, Ok((text, code))
                if text.contains("query=complete") && *code == ExitCode::SUCCESS),
            "{rendered:?}"
        );
    }
}
