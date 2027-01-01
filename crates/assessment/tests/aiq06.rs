#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::{
    history::h05::{
        FixedOffset, HistoryError, HistoryFileInput, HistoryIndex, HistoryPolicy, SnapshotId,
    },
    query::{q01, q03, q06},
    snapshot::SnapshotIdentity,
};
use inventory_core::{catalog::runtime::RuntimeCatalog, record::Record};
use inventory_fleet_core::Partition;
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;
#[path = "../../../tests/integration/asof_sql_cli/fixture.rs"]
mod fixture;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Revision<'a> = (u64, i64, &'a [(&'a str, &'a Record)]);

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(fixture::CATALOG)?)
}

fn scope() -> q01::Scope<'static> {
    q01::Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("global"),
    }
}

fn history_index(
    catalog: &RuntimeCatalog<'_>,
    directory: &Path,
    revisions: &[Revision<'_>],
    timezone_offset_seconds: i32,
) -> TestResult<HistoryIndex> {
    let mut paths = Vec::<PathBuf>::new();
    let mut ids = Vec::new();
    for (id, timestamp, resources) in revisions {
        let rows = resources
            .iter()
            .map(|(resource_id, record)| fixture::InventoryRow {
                kind: fixture::KNOWN_KIND,
                id: resource_id,
                record,
            })
            .collect::<Vec<_>>();
        let bytes = fixture::snapshot(catalog, *timestamp, &rows)?;
        ids.push(*id);
        let path = directory.join(format!("revision-{id}.snap"));
        fs::write(&path, bytes)?;
        paths.push(path);
    }
    let mut inputs = Vec::new();
    for (id, path) in ids.iter().zip(&paths) {
        inputs.push(HistoryFileInput {
            id: SnapshotId::new(*id)?,
            path,
        });
    }
    let offset = FixedOffset::new(timezone_offset_seconds)?;
    let policy = HistoryPolicy::from_utc(offset, 0)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    Ok(HistoryIndex::build(&identity, policy, &inputs)?)
}

fn options(cancel: &CancellationToken) -> q06::SqlAsOfQueryOptions<'_> {
    q06::SqlAsOfQueryOptions {
        ast_limits: q03::AstLimits::default(),
        budget: q03::QueryBudget::default(),
        cancel,
    }
}

async fn query(
    index: &HistoryIndex,
    catalog: &RuntimeCatalog<'_>,
    at: i64,
    sql: &str,
) -> Result<q06::AsOfQueryResult, q06::AsOfQueryError> {
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    q06::execute_sql_as_of(
        index,
        &identity,
        at,
        catalog,
        scope(),
        sql,
        options(&CancellationToken::new()),
    )
    .await
}

fn selected_id(result: &q06::AsOfQueryResult) -> Option<&str> {
    match &result.outcome {
        q03::QueryOutcome::Complete { rows, .. } => {
            rows.first()?.0.first().and_then(|value| match value {
                q03::Scalar::Text(text_value) => Some(text_value.as_ref()),
                _ => None,
            })
        }
        _ => None,
    }
}

#[tokio::test]
async fn prior_deleted_resource_is_queryable_and_missing_history_cannot_reuse_it() -> TestResult {
    let catalog = catalog()?;
    let deleted =
        fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "deleted-before-current")?;
    let current = fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "current-only")?;
    let directory = tempfile::tempdir()?;
    let old = [("i-deleted", &deleted)];
    let latest = [("i-current", &current)];
    let revisions = [(1, 10_000, old.as_slice()), (2, 20_000, latest.as_slice())];
    let history = history_index(&catalog, directory.path(), &revisions, 0)?;
    let offset_history = history_index(&catalog, directory.path(), &revisions, 3_600)?;
    let sql = "SELECT id, display_name FROM resources ORDER BY id";

    let prior = query(&history, &catalog, 15_000, sql).await?;
    let valid_before_missing = query(&history, &catalog, 15_000, sql).await?;
    check_eq!(selected_id(&valid_before_missing), Some("i-deleted"));
    let unavailable_first = query(&history, &catalog, 9_999, sql).await?;
    check_eq!(
        unavailable_first.outcome,
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore)
    );
    check!(unavailable_first.source.is_none());
    check_eq!(selected_id(&prior), Some("i-deleted"));
    check_eq!(
        prior
            .source
            .as_ref()
            .map(|source| source.provenance.revision_id.as_str()),
        Some("1")
    );
    check_eq!(
        prior
            .source
            .as_ref()
            .map(|source| source.provenance.revision_time_ms),
        Some(10_000)
    );
    check_eq!(
        prior.source.as_ref().map(|source| source.coverage),
        Some(q01::ScopeCoverageState::Complete)
    );
    let offset_prior = query(&offset_history, &catalog, 3_615_000, sql).await?;
    check_eq!(offset_prior.outcome, prior.outcome);
    check_eq!(offset_prior.source, prior.source);

    check_eq!(
        unavailable_first.outcome,
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore)
    );
    check!(unavailable_first.source.is_none());
    let unavailable = query(&history, &catalog, 9_999, sql).await?;
    check_eq!(
        unavailable.outcome,
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore)
    );
    check!(unavailable.source.is_none());
    let recovered = query(&history, &catalog, 15_000, sql).await?;
    check_eq!(selected_id(&recovered), Some("i-deleted"));
    check_eq!(recovered.source, prior.source);

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let cancelled_result = q06::execute_sql_as_of(
        &history,
        &identity,
        15_000,
        &catalog,
        scope(),
        sql,
        q06::SqlAsOfQueryOptions {
            ast_limits: q03::AstLimits::default(),
            budget: q03::QueryBudget::default(),
            cancel: &cancelled,
        },
    )
    .await?;
    check_eq!(cancelled_result.outcome, q03::QueryOutcome::Cancelled);
    check!(cancelled_result.source.is_none());
    Ok(())
}

#[tokio::test]
async fn negative_offset_uses_the_same_utc_revision() -> TestResult {
    let catalog = catalog()?;
    let record = fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "same-utc-revision")?;
    let resources = [("i-present", &record)];
    let revisions = [
        (1, 10_000_000, resources.as_slice()),
        (2, 20_000_000, resources.as_slice()),
    ];
    let directory = tempfile::tempdir()?;
    let utc = history_index(&catalog, directory.path(), &revisions, 0)?;
    let offset = history_index(&catalog, directory.path(), &revisions, -3_600)?;
    let sql = "SELECT id FROM resources ORDER BY id";
    let utc_result = query(&utc, &catalog, 15_000_000, sql).await?;
    let offset_result = query(&offset, &catalog, 11_400_000, sql).await?;
    check_eq!(selected_id(&utc_result), Some("i-present"));
    check_eq!(offset_result.outcome, utc_result.outcome);
    check_eq!(offset_result.source, utc_result.source);
    Ok(())
}

#[tokio::test]
async fn equal_timestamp_tie_is_stable_and_offset_equivalent() -> TestResult {
    let catalog = catalog()?;
    let low = fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "low")?;
    let high = fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "high")?;
    let low_rows = [("i-low", &low)];
    let high_rows = [("i-high", &high)];
    let revisions = [
        (2, 10_000, low_rows.as_slice()),
        (3, 10_000, high_rows.as_slice()),
    ];
    let directory = tempfile::tempdir()?;
    let utc = history_index(&catalog, directory.path(), &revisions, 0)?;
    let offset = history_index(&catalog, directory.path(), &revisions, 3_600)?;
    let sql = "SELECT id FROM resources ORDER BY id";
    let first = query(&utc, &catalog, 10_000, sql).await?;
    let equivalent = query(&offset, &catalog, 3_610_000, sql).await?;
    check_eq!(selected_id(&first), Some("i-high"));
    check_eq!(equivalent.outcome, first.outcome);
    check_eq!(equivalent.source, first.source);
    Ok(())
}

#[tokio::test]
async fn no_matching_snapshot_fails_after_valid_query_without_stale_provenance() -> TestResult {
    let catalog = catalog()?;
    let record = fixture::record_with_name(&catalog, fixture::KNOWN_KIND, "only-revision")?;
    let resources = [("i-present", &record)];
    let revisions = [(1, 10_000, resources.as_slice())];
    let directory = tempfile::tempdir()?;
    let history = history_index(&catalog, directory.path(), &revisions, 0)?;
    let valid = query(&history, &catalog, 10_000, "SELECT id FROM resources").await?;
    check_eq!(selected_id(&valid), Some("i-present"));
    let missing = query(&history, &catalog, 9_999, "SELECT id FROM resources").await?;
    check_eq!(
        missing.outcome,
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore)
    );
    check!(missing.source.is_none());
    Ok(())
}

#[test]
fn utc_retention_policy_preserves_local_constructor_and_rejects_negative_utc() -> TestResult {
    let offset = FixedOffset::new(-3_600)?;
    let epoch = HistoryPolicy::from_utc(offset, 0)?;
    check_eq!(epoch.timezone(), offset);
    check_eq!(epoch.retention_start_utc_ms(), 0);
    check!(matches!(
        HistoryPolicy::from_utc(offset, -1),
        Err(HistoryError::InvalidTimestamp)
    ));
    let local_epoch = HistoryPolicy::new(FixedOffset::new(3_600)?, 3_600_000)?;
    check_eq!(local_epoch.retention_start_utc_ms(), 0);
    Ok(())
}
