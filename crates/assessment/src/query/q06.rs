mod decision;

use super::{q01, q03};
use crate::{
    history::h05::{HistoryError, HistoryIndex, SnapshotId},
    snapshot::{
        SnapshotIdentity,
        snap::{Snapshot, SnapshotError},
    },
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const MAX_PROJECTED_BYTES: usize = 16_777_216;
const RESOURCE_COLUMNS: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsOfSource {
    pub provenance: q03::QueryProvenance,
    pub coverage: q01::ScopeCoverageState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsOfQueryResult {
    pub outcome: q03::QueryOutcome,
    pub source: Option<AsOfSource>,
}

pub struct AsOfQueryOptions<'a> {
    pub budget: q03::QueryBudget,
    pub cancel: &'a CancellationToken,
}

pub struct SqlAsOfQueryOptions<'a> {
    pub ast_limits: q03::AstLimits,
    pub budget: q03::QueryBudget,
    pub cancel: &'a CancellationToken,
}

#[derive(Debug, thiserror::Error)]
pub enum AsOfQueryError {
    #[error(transparent)]
    History(#[from] HistoryError),
    #[error(transparent)]
    Inventory(#[from] q01::RelationError),
    #[error(transparent)]
    Tables(#[from] q03::SnapshotError),
    #[error("inventory page sequence did not retain one source coverage state")]
    CoverageChanged,
    #[error("inventory page sequence exceeded its bounded page count")]
    PageLimit,
    #[error("inventory projection contains a value outside the supported scalar bound")]
    ValueLimit,
}

struct PreparedSource {
    tables: q03::SnapshotTables,
    source: AsOfSource,
}

enum Preparation {
    Cancelled,
    Unavailable,
    Ready(PreparedSource),
}

pub async fn execute_as_of(
    history: &HistoryIndex,
    expected: &SnapshotIdentity<'_>,
    local_timestamp_ms: i64,
    catalog: &RuntimeCatalog<'_>,
    scope: q01::Scope<'_>,
    plan: &q03::CompiledReadPlan,
    options: AsOfQueryOptions<'_>,
) -> Result<AsOfQueryResult, AsOfQueryError> {
    let prepared = match prepare_selected(
        history,
        expected,
        local_timestamp_ms,
        catalog,
        scope,
        options.cancel,
    )? {
        Preparation::Cancelled => return Ok(cancelled_result()),
        Preparation::Unavailable => return Ok(unavailable_result()),
        Preparation::Ready(prepared) => prepared,
    };
    let outcome =
        q03::execute_snapshot(&prepared.tables, plan, options.budget, options.cancel).await;
    let cancelled =
        options.cancel.is_cancelled() || matches!(&outcome, q03::QueryOutcome::Cancelled);
    Ok(publish_result(outcome, Some(prepared.source), cancelled))
}

pub async fn execute_sql_as_of(
    history: &HistoryIndex,
    expected: &SnapshotIdentity<'_>,
    local_timestamp_ms: i64,
    catalog: &RuntimeCatalog<'_>,
    scope: q01::Scope<'_>,
    sql: &str,
    options: SqlAsOfQueryOptions<'_>,
) -> Result<AsOfQueryResult, AsOfQueryError> {
    let prepared = match prepare_selected(
        history,
        expected,
        local_timestamp_ms,
        catalog,
        scope,
        options.cancel,
    )? {
        Preparation::Cancelled => return Ok(cancelled_result()),
        Preparation::Unavailable => return Ok(unavailable_result()),
        Preparation::Ready(prepared) => prepared,
    };
    let outcome = match q03::parse_read_ast(sql, options.ast_limits)
        .and_then(|ast| q03::compile_read_plan(ast, prepared.tables.schema()))
    {
        Ok(plan) => {
            q03::execute_snapshot(&prepared.tables, &plan, options.budget, options.cancel).await
        }
        Err(error) => q03::QueryOutcome::Rejected(error),
    };
    let cancelled =
        options.cancel.is_cancelled() || matches!(&outcome, q03::QueryOutcome::Cancelled);
    Ok(publish_result(outcome, Some(prepared.source), cancelled))
}

fn prepare_selected(
    history: &HistoryIndex,
    expected: &SnapshotIdentity<'_>,
    local_timestamp_ms: i64,
    catalog: &RuntimeCatalog<'_>,
    scope: q01::Scope<'_>,
    cancel: &CancellationToken,
) -> Result<Preparation, AsOfQueryError> {
    if cancel.is_cancelled() {
        return Ok(Preparation::Cancelled);
    }
    let selected = history.with_as_of(expected, local_timestamp_ms, |id, snapshot| {
        prepare_snapshot(id, snapshot, catalog, scope, cancel)
    });
    match selected {
        Ok(Some(Ok(_))) if cancel.is_cancelled() => Ok(Preparation::Cancelled),
        Ok(Some(Ok(prepared))) => Ok(Preparation::Ready(prepared)),
        Ok(None) if cancel.is_cancelled() => Ok(Preparation::Cancelled),
        Ok(None) => Ok(Preparation::Unavailable),
        Ok(Some(Err(error))) => preparation_error(error, cancel.is_cancelled()),
        Err(error) => preparation_error(error.into(), cancel.is_cancelled()),
    }
}

fn preparation_error(
    error: AsOfQueryError,
    cancelled: bool,
) -> Result<Preparation, AsOfQueryError> {
    let proof = match &error {
        AsOfQueryError::History(HistoryError::BeforeRetentionBoundary) => {
            decision::ProofError::SnapshotOutsideRetention
        }
        AsOfQueryError::History(HistoryError::Snapshot(SnapshotError::Identity(mismatch))) => {
            if !mismatch.partition_matches {
                decision::ProofError::MissingHistoryIdentity
            } else if !mismatch.catalog_matches {
                decision::ProofError::CatalogIdentityMismatch
            } else {
                decision::ProofError::SnapshotIdentityMismatch
            }
        }
        AsOfQueryError::History(HistoryError::Snapshot(_)) => decision::ProofError::SnapshotDecode,
        AsOfQueryError::History(_)
        | AsOfQueryError::Inventory(_)
        | AsOfQueryError::Tables(_)
        | AsOfQueryError::CoverageChanged
        | AsOfQueryError::PageLimit
        | AsOfQueryError::ValueLimit => decision::ProofError::InvalidSnapshot,
    };
    match decision::decide(Some(decision::proof_error(proof)), cancelled) {
        decision::Decision::Cancelled => Ok(Preparation::Cancelled),
        decision::Decision::Ready
        | decision::Decision::Unavailable
        | decision::Decision::Rejected => Err(error),
    }
}

pub fn resource_schema() -> Result<q03::SnapshotSchema, q03::SnapshotError> {
    q03::SnapshotSchema::new(vec![q03::RelationSchema::new(
        "resources",
        vec![
            q03::ColumnSchema::new("account", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("region", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("kind", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("kind_state", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("display_name", q03::ScalarType::Text, true),
            q03::ColumnSchema::new("confidence", q03::ScalarType::Text, false),
        ],
    )])
    .map_err(|_| q03::SnapshotError::SchemaMismatch)
}

fn prepare_snapshot(
    id: SnapshotId,
    snapshot: &Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    scope: q01::Scope<'_>,
    cancel: &CancellationToken,
) -> Result<PreparedSource, AsOfQueryError> {
    let schema = resource_schema()?;
    let (rows, coverage) = resource_rows(snapshot, catalog, scope, cancel)?;
    let provenance = q03::QueryProvenance::new(
        id.value().to_string(),
        snapshot.finished_at_ms(),
        *snapshot.identity().catalog_digest,
    );
    let tables = q03::SnapshotTables::new(
        schema,
        vec![q03::SnapshotTable::new("resources", rows)],
        provenance.clone(),
    )?;
    Ok(PreparedSource {
        tables,
        source: AsOfSource {
            provenance,
            coverage,
        },
    })
}

fn resource_rows(
    snapshot: &Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    scope: q01::Scope<'_>,
    cancel: &CancellationToken,
) -> Result<(Vec<Vec<q03::Scalar>>, q01::ScopeCoverageState), AsOfQueryError> {
    let mut rows = Vec::new();
    let mut cursor = None;
    let mut coverage = None;
    let mut page_count = 0usize;
    let mut projected_bytes = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err(q01::RelationError::Cancelled.into());
        }
        page_count = page_count.checked_add(1).ok_or(AsOfQueryError::PageLimit)?;
        if page_count > q03::MAX_INPUT_ROWS.div_ceil(q01::MAX_PAGE_SIZE) {
            return Err(AsOfQueryError::PageLimit);
        }
        let page = q01::InventoryPage::query(
            snapshot,
            catalog,
            q01::InventoryPageRequest {
                scope,
                after: cursor,
                limit: q01::MAX_PAGE_SIZE,
            },
            cancel,
        )?;
        match coverage {
            Some(expected) if expected != page.coverage() => {
                return Err(AsOfQueryError::CoverageChanged);
            }
            None => coverage = Some(page.coverage()),
            _ => {}
        }
        for result in page.rows() {
            let row = result?;
            if rows.len() >= q03::MAX_INPUT_ROWS {
                return Err(q03::SnapshotError::Limit.into());
            }
            let cells = project_row(row, &mut projected_bytes)?;
            rows.try_reserve(1).map_err(|_| q03::SnapshotError::Limit)?;
            rows.push(cells);
        }
        cursor = page.next();
        if cursor.is_none() {
            return coverage
                .map(|item_coverage| (rows, item_coverage))
                .ok_or(AsOfQueryError::CoverageChanged);
        }
    }
}

fn project_row(
    row: q01::InventoryPageRow<'_, '_>,
    projected_bytes: &mut usize,
) -> Result<Vec<q03::Scalar>, AsOfQueryError> {
    let kind = match row.identity.kind {
        q01::KindState::Known(kind) => (kind, "known"),
        q01::KindState::Unknown(kind) => (kind, "unknown"),
    };
    let mut cells = Vec::new();
    cells
        .try_reserve_exact(RESOURCE_COLUMNS)
        .map_err(|_| q03::SnapshotError::Limit)?;
    append_text(&mut cells, row.identity.account, projected_bytes)?;
    append_text(&mut cells, row.identity.region, projected_bytes)?;
    append_text(&mut cells, kind.0, projected_bytes)?;
    append_text(&mut cells, kind.1, projected_bytes)?;
    append_text(&mut cells, row.identity.id, projected_bytes)?;
    match row.display_name {
        Some(name) => append_text(&mut cells, name, projected_bytes)?,
        None => cells.push(q03::Scalar::Null),
    }
    append_text(&mut cells, confidence_name(row.confidence), projected_bytes)?;
    Ok(cells)
}

fn append_text(
    cells: &mut Vec<q03::Scalar>,
    value: &str,
    projected_bytes: &mut usize,
) -> Result<(), AsOfQueryError> {
    let encoded = value
        .len()
        .checked_add(5)
        .ok_or(AsOfQueryError::ValueLimit)?;
    if encoded > q03::MAX_VALUE_BYTES {
        return Err(AsOfQueryError::ValueLimit);
    }
    *projected_bytes = projected_bytes
        .checked_add(encoded)
        .filter(|bytes| *bytes <= MAX_PROJECTED_BYTES)
        .ok_or(AsOfQueryError::ValueLimit)?;
    cells.push(q03::Scalar::Text(Arc::from(value)));
    Ok(())
}

fn publish_result(
    outcome: q03::QueryOutcome,
    source: Option<AsOfSource>,
    cancelled: bool,
) -> AsOfQueryResult {
    let error = match &outcome {
        q03::QueryOutcome::Complete { .. } | q03::QueryOutcome::Truncated { .. } => None,
        q03::QueryOutcome::Unavailable(_) => Some(decision::proof_error(
            decision::ProofError::NoRevisionAtOrBefore,
        )),
        q03::QueryOutcome::Cancelled => Some(decision::DecisionError::Cancelled),
        q03::QueryOutcome::Rejected(_) => Some(decision::DecisionError::Rejected),
    };
    let class = if decision::decide(error, cancelled) == decision::Decision::Cancelled {
        decision::OutcomeClass::Cancelled
    } else {
        match &outcome {
            q03::QueryOutcome::Complete { .. } => decision::OutcomeClass::Complete,
            q03::QueryOutcome::Truncated { .. } => decision::OutcomeClass::Truncated,
            q03::QueryOutcome::Unavailable(_) => decision::OutcomeClass::Unavailable,
            q03::QueryOutcome::Cancelled => decision::OutcomeClass::Cancelled,
            q03::QueryOutcome::Rejected(_) => decision::OutcomeClass::Rejected,
        }
    };
    let publication = decision::publication(class, cancelled);
    let inner_outcome = match publication {
        decision::Publication::Cancelled => q03::QueryOutcome::Cancelled,
        decision::Publication::PublishedComplete
        | decision::Publication::PublishedTruncated
        | decision::Publication::Unavailable
        | decision::Publication::PublishedRejection => outcome,
    };
    let inner_source = match publication {
        decision::Publication::PublishedComplete
        | decision::Publication::PublishedTruncated
        | decision::Publication::PublishedRejection => source,
        decision::Publication::Unavailable | decision::Publication::Cancelled => None,
    };
    AsOfQueryResult {
        outcome: inner_outcome,
        source: inner_source,
    }
}

fn cancelled_result() -> AsOfQueryResult {
    publish_result(q03::QueryOutcome::Cancelled, None, true)
}

fn unavailable_result() -> AsOfQueryResult {
    publish_result(
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore),
        None,
        false,
    )
}

const fn confidence_name(confidence: q01::Confidence) -> &'static str {
    match confidence {
        q01::Confidence::Verified => "verified",
        q01::Confidence::Partial => "partial",
        q01::Confidence::Unknown => "unknown",
    }
}
