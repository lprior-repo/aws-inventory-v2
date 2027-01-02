use crate::cli::SqlArgs;
use anyhow::ensure;
use inventory_assessment::{
    history::h05::{
        FixedOffset, HistoryFileInput, HistoryPolicy, MAX_HISTORY_SNAPSHOTS, SnapshotId,
    },
    query::{q01, q03},
};
use inventory_fleet_core::Partition;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

const DEFAULT_SQL: &str =
    "SELECT account, region, kind, id FROM resources ORDER BY account, region, kind, id LIMIT 50";
const DEFAULT_POSTGRES_SQL: &str = "SELECT name, kind, region, id FROM inventory.resources ORDER BY account, region, kind, id LIMIT 50";
const DEFAULT_HISTORY_CATALOG: &str = "catalog/aws-api.catalog";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RequiredArgs<'a> {
    pub(super) history_dir: &'a Path,
    pub(super) as_of_local_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LocalQueryPlan<'a> {
    pub(super) catalog_path: &'a Path,
    pub(super) partition: Partition,
    pub(super) scope: q01::Scope<'a>,
    pub(super) budget: q03::QueryBudget,
    pub(super) sql: &'a str,
}

pub(super) fn requested(options: &SqlArgs) -> bool {
    options.local_history
        || options.history_dir.is_some()
        || options.as_of_local_ms.is_some()
        || options.timezone_offset_seconds != 0
        || options.history_catalog.is_some()
        || options.account.is_some()
        || options.region.is_some()
}

pub(super) fn validate_required_args(options: &SqlArgs) -> anyhow::Result<RequiredArgs<'_>> {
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
    Ok(RequiredArgs {
        history_dir,
        as_of_local_ms,
    })
}

pub(super) fn prepare_local_query(options: &SqlArgs) -> anyhow::Result<LocalQueryPlan<'_>> {
    let partition = crate::cli::parse_partition(&options.partition)?;
    let budget = build_budget(options.limit)?;
    let sql = match options.sql.as_deref() {
        Some(sql) => sql,
        None => DEFAULT_POSTGRES_SQL,
    };
    Ok(LocalQueryPlan {
        catalog_path: catalog_path(options),
        partition,
        scope: build_scope(options, partition),
        budget,
        sql: effective_sql(sql),
    })
}

fn catalog_path(options: &SqlArgs) -> &Path {
    match options.history_catalog.as_deref() {
        Some(path) => path,
        None => Path::new(DEFAULT_HISTORY_CATALOG),
    }
}

fn build_scope(options: &SqlArgs, partition: Partition) -> q01::Scope<'_> {
    q01::Scope {
        partition: partition.as_str(),
        account: options.account.as_deref(),
        region: options.region.as_deref(),
    }
}

fn validate_limit(limit: usize) -> anyhow::Result<usize> {
    ensure!(
        limit > 0 && limit <= q03::MAX_OUTPUT_ROWS,
        "local SQL row limit must be positive and at most {}",
        q03::MAX_OUTPUT_ROWS
    );
    Ok(limit)
}

fn build_budget(limit: usize) -> anyhow::Result<q03::QueryBudget> {
    let max_rows = validate_limit(limit)?;
    Ok(q03::QueryBudget {
        max_rows,
        max_bytes: inventory_engine::sql::Bounds::default().bytes,
        ..Default::default()
    })
}

fn effective_sql(sql: &str) -> &str {
    if sql == DEFAULT_POSTGRES_SQL {
        DEFAULT_SQL
    } else {
        sql
    }
}

fn is_snapshot_path(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("snap"))
}

pub(super) fn select_snapshot_paths<I, E>(entries: I) -> anyhow::Result<Vec<PathBuf>>
where
    I: IntoIterator<Item = Result<PathBuf, E>>,
    E: Into<anyhow::Error>,
{
    let mut paths = Vec::new();
    paths
        .try_reserve(1)
        .map_err(|_| anyhow::anyhow!("local history allocation failed"))?;
    for entry in entries {
        let path = entry.map_err(Into::into)?;
        if !is_snapshot_path(&path) {
            continue;
        }
        ensure!(
            paths.len() < MAX_HISTORY_SNAPSHOTS,
            "caller-selected local history exceeds its snapshot count bound"
        );
        paths
            .try_reserve(1)
            .map_err(|_| anyhow::anyhow!("local history allocation failed"))?;
        paths.push(path);
    }
    paths.sort_unstable();
    Ok(paths)
}

pub(super) fn history_file_inputs(paths: &[PathBuf]) -> anyhow::Result<Vec<HistoryFileInput<'_>>> {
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
    Ok(inputs)
}

pub(super) fn history_policy(timezone_offset_seconds: i32) -> anyhow::Result<HistoryPolicy> {
    let timezone = FixedOffset::new(timezone_offset_seconds)?;
    HistoryPolicy::from_utc(timezone, 0).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_args() -> SqlArgs {
        SqlArgs {
            database: None,
            database_env: None,
            sql: Some(DEFAULT_POSTGRES_SQL.to_owned()),
            limit: inventory_engine::sql::Bounds::default().rows,
            history_dir: None,
            as_of_local_ms: None,
            timezone_offset_seconds: 0,
            history_catalog: None,
            account: None,
            region: None,
            local_history: false,
            partition: "aws".to_owned(),
        }
    }

    #[test]
    fn requested_is_false_without_local_history_flags() {
        let mut args = default_args();
        assert!(!requested(&args));
        args.database = "reader-connection".parse().ok();
        args.database_env = Some("READER_URL".to_owned());
        assert!(!requested(&args));
    }

    #[test]
    fn requested_is_true_when_any_local_history_flag_is_present() {
        let mut local = default_args();
        local.local_history = true;
        assert!(requested(&local));

        let mut dir = default_args();
        dir.history_dir = Some(PathBuf::from("/tmp/snaps"));
        assert!(requested(&dir));

        let mut as_of = default_args();
        as_of.as_of_local_ms = Some(0);
        assert!(requested(&as_of));

        let mut positive_tz = default_args();
        positive_tz.timezone_offset_seconds = 3_600;
        assert!(requested(&positive_tz));

        let mut negative_tz = default_args();
        negative_tz.timezone_offset_seconds = -3_600;
        assert!(requested(&negative_tz));

        let mut catalog = default_args();
        catalog.history_catalog = Some(PathBuf::from("custom.catalog"));
        assert!(requested(&catalog));

        let mut account = default_args();
        account.account = Some("123456789012".to_owned());
        assert!(requested(&account));

        let mut region = default_args();
        region.region = Some("us-east-1".to_owned());
        assert!(requested(&region));
    }

    #[test]
    fn validate_required_args_enforces_all_mandatory_flags() {
        let missing_opt_in = default_args();
        assert!(matches!(
            validate_required_args(&missing_opt_in),
            Err(error) if error.to_string().contains("--local-history is required")
        ));

        let mut missing_dir = default_args();
        missing_dir.local_history = true;
        assert!(matches!(
            validate_required_args(&missing_dir),
            Err(error) if error.to_string().contains("--history-dir is required")
        ));

        let mut missing_time = default_args();
        missing_time.local_history = true;
        missing_time.history_dir = Some(PathBuf::from("/tmp/history"));
        assert!(matches!(
            validate_required_args(&missing_time),
            Err(error) if error.to_string().contains("--as-of-local-ms is required")
        ));
    }

    #[test]
    fn validate_required_args_returns_directory_and_timestamp() {
        let mut args = default_args();
        args.local_history = true;
        args.history_dir = Some(PathBuf::from("/tmp/history"));
        args.as_of_local_ms = Some(15_000_000);
        assert!(matches!(
            validate_required_args(&args),
            Ok(RequiredArgs {
                history_dir,
                as_of_local_ms: 15_000_000,
            }) if history_dir == Path::new("/tmp/history")
        ));
    }

    #[test]
    fn prepare_local_query_applies_defaults_and_substitutes_default_sql() {
        let args = default_args();
        assert!(matches!(
            prepare_local_query(&args),
            Ok(plan)
                if plan.catalog_path == Path::new(DEFAULT_HISTORY_CATALOG)
                    && plan.partition == Partition::Aws
                    && plan.scope == q01::Scope {
                        partition: "aws",
                        account: None,
                        region: None,
                    }
                    && plan.budget.max_rows == inventory_engine::sql::Bounds::default().rows
                    && plan.budget.max_bytes == inventory_engine::sql::Bounds::default().bytes
                    && plan.sql == DEFAULT_SQL
        ));
    }

    #[test]
    fn prepare_local_query_preserves_custom_catalog_scope_limit_and_sql() {
        let mut args = default_args();
        args.history_catalog = Some(PathBuf::from("custom/aws.catalog"));
        args.account = Some("123456789012".to_owned());
        args.region = Some("us-west-2".to_owned());
        args.limit = 42;
        args.sql = Some("SELECT id FROM resources ORDER BY id".to_owned());
        assert!(matches!(
            prepare_local_query(&args),
            Ok(plan)
                if plan.catalog_path == Path::new("custom/aws.catalog")
                    && plan.partition == Partition::Aws
                    && plan.scope == q01::Scope {
                        partition: "aws",
                        account: Some("123456789012"),
                        region: Some("us-west-2"),
                    }
                    && plan.budget.max_rows == 42
                    && plan.budget.max_bytes == inventory_engine::sql::Bounds::default().bytes
                    && plan.sql == "SELECT id FROM resources ORDER BY id"
        ));
    }

    #[test]
    fn effective_sql_only_substitutes_exact_default_postgres_sql() {
        assert_eq!(effective_sql(DEFAULT_POSTGRES_SQL), DEFAULT_SQL);
        assert_eq!(
            effective_sql("SELECT id FROM resources"),
            "SELECT id FROM resources"
        );
        assert_eq!(effective_sql(DEFAULT_SQL), DEFAULT_SQL);
    }

    #[test]
    fn validate_limit_and_build_budget_enforce_row_bounds() {
        assert!(matches!(
            validate_limit(0),
            Err(error) if error.to_string().contains("local SQL row limit must be positive")
        ));
        assert!(matches!(
            validate_limit(q03::MAX_OUTPUT_ROWS.saturating_add(1)),
            Err(error) if error.to_string().contains("local SQL row limit must be positive")
        ));
        assert!(matches!(
            build_budget(0),
            Err(error) if error.to_string().contains("local SQL row limit must be positive")
        ));
        assert!(matches!(
            build_budget(q03::MAX_OUTPUT_ROWS.saturating_add(1)),
            Err(error) if error.to_string().contains("local SQL row limit must be positive")
        ));

        for limit in [1, 50, q03::MAX_OUTPUT_ROWS] {
            assert!(matches!(
                build_budget(limit),
                Ok(budget)
                    if budget.max_rows == limit
                        && budget.max_bytes == inventory_engine::sql::Bounds::default().bytes
                        && budget.validate().is_ok()
            ));
        }
    }

    #[test]
    fn select_snapshot_paths_filters_snap_extension_and_sorts_deterministically() {
        let entries = [
            PathBuf::from("/history/c.snap"),
            PathBuf::from("/history/readme.txt"),
            PathBuf::from("/history/a.snap"),
            PathBuf::from("/history/b.snap.tmp"),
            PathBuf::from("/history/no_extension"),
            PathBuf::from("/history/UPPER.SNAP"),
            PathBuf::from("/history/b.snap"),
        ];
        let selected = select_snapshot_paths(entries.into_iter().map(Ok::<_, std::io::Error>));
        assert!(matches!(
            selected,
            Ok(paths)
                if paths == vec![
                    PathBuf::from("/history/a.snap"),
                    PathBuf::from("/history/b.snap"),
                    PathBuf::from("/history/c.snap"),
                ]
        ));
    }

    #[test]
    fn select_snapshot_paths_enforces_snapshot_count_bound() {
        let at_bound = (0..MAX_HISTORY_SNAPSHOTS)
            .map(|index| PathBuf::from(format!("/history/{index:05}.snap")))
            .chain(std::iter::once(PathBuf::from("/history/ignored.txt")))
            .map(Ok::<_, std::io::Error>);
        assert!(matches!(
            select_snapshot_paths(at_bound),
            Ok(paths) if paths.len() == MAX_HISTORY_SNAPSHOTS
        ));

        let over_bound = (0..=MAX_HISTORY_SNAPSHOTS)
            .map(|index| PathBuf::from(format!("/history/{index:05}.snap")))
            .map(Ok::<_, std::io::Error>);
        assert!(matches!(
            select_snapshot_paths(over_bound),
            Err(error) if error.to_string().contains("exceeds its snapshot count bound")
        ));
    }

    #[test]
    fn select_snapshot_paths_propagates_directory_entry_errors() {
        let entries = vec![
            Ok(PathBuf::from("/history/a.snap")),
            Err(std::io::Error::other("simulated read_dir failure")),
        ];
        assert!(matches!(
            select_snapshot_paths(entries),
            Err(error) if error.to_string().contains("simulated read_dir failure")
        ));
    }

    #[test]
    fn history_file_inputs_assigns_sequential_one_based_snapshot_ids() {
        let empty: [PathBuf; 0] = [];
        assert!(matches!(
            history_file_inputs(&empty),
            Ok(inputs) if inputs.is_empty()
        ));

        let paths = [
            PathBuf::from("/history/a.snap"),
            PathBuf::from("/history/b.snap"),
            PathBuf::from("/history/c.snap"),
        ];
        let inputs = history_file_inputs(&paths);
        assert!(matches!(
            &inputs,
            Ok(items)
                if items.len() == 3
                    && items.first().is_some_and(|item| item.id.value() == 1
                        && item.path == Path::new("/history/a.snap"))
                    && items.get(1).is_some_and(|item| item.id.value() == 2
                        && item.path == Path::new("/history/b.snap"))
                    && items.get(2).is_some_and(|item| item.id.value() == 3
                        && item.path == Path::new("/history/c.snap"))
        ));
    }

    #[test]
    fn history_policy_validates_timezone_offset_bounds() {
        for offset in [-50_400, -3_600, 0, 3_600, 50_400] {
            assert!(matches!(
                history_policy(offset),
                Ok(policy)
                    if policy.timezone().seconds_east_of_utc() == offset
                        && policy.retention_start_utc_ms() == 0
            ));
        }
        assert!(history_policy(50_401).is_err());
        assert!(history_policy(-50_401).is_err());
    }
}
