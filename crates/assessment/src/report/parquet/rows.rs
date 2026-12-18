use super::decision;
use super::schema::{
    CURRENT_PARQUET_SCHEMA, MAX_PARQUET_BATCH_ROWS, ParquetCoverageRow, ParquetFindingRow,
    ParquetFindingSummaryRow, ParquetResourceMetadata, ParquetResourceRow, Schema, SchemaError,
    SchemaFamily, project_view, project_view_with_resource_metadata,
};

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ParquetRowsError {
    #[error(transparent)]
    Schema(#[from] SchemaError),
    #[error("cannot reserve {family:?} row batch")]
    Allocation { family: SchemaFamily },
    #[error("row count overflow in {family:?} row batch")]
    RowCountOverflow { family: SchemaFamily },
    #[error("share-safe Parquet rows require an approved share-safe projection")]
    ShareProjectionUnavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParquetRowsAudience {
    Private,
    ShareSafe,
}

pub fn project_rows_for_audience<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    audience: ParquetRowsAudience,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    match audience {
        ParquetRowsAudience::Private if decision::private_projection_admitted(false) => {
            project_private_rows(view)
        }
        ParquetRowsAudience::ShareSafe if !decision::private_projection_admitted(true) => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
        ParquetRowsAudience::Private | ParquetRowsAudience::ShareSafe => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
    }
}

pub fn project_rows_for_audience_with_resource_metadata<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
    audience: ParquetRowsAudience,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    match audience {
        ParquetRowsAudience::Private if decision::private_projection_admitted(false) => {
            project_private_rows_with_resource_metadata(view, resource_metadata)
        }
        ParquetRowsAudience::ShareSafe if !decision::private_projection_admitted(true) => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
        ParquetRowsAudience::Private | ParquetRowsAudience::ShareSafe => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
    }
}

#[derive(Debug)]
pub struct ParquetPrivateRowsBatch<'data> {
    resource_rows: Vec<ParquetResourceRow<'data>>,
    finding_rows: Vec<ParquetFindingRow<'data>>,
    finding_summaries: Vec<ParquetFindingSummaryRow<'data>>,
    coverage_rows: Vec<ParquetCoverageRow<'data>>,
}

impl<'data> ParquetPrivateRowsBatch<'data> {
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        CURRENT_PARQUET_SCHEMA.schema(family)
    }

    pub fn resource_rows(&self) -> &[ParquetResourceRow<'data>] {
        &self.resource_rows
    }

    pub fn finding_rows(&self) -> &[ParquetFindingRow<'data>] {
        &self.finding_rows
    }

    pub fn finding_summaries(&self) -> &[ParquetFindingSummaryRow<'data>] {
        &self.finding_summaries
    }

    pub fn coverage_rows(&self) -> &[ParquetCoverageRow<'data>] {
        &self.coverage_rows
    }
}

pub fn project_private_rows<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    let projected = project_view(view)?;
    materialize_rows(
        projected.resource_rows(),
        projected.finding_rows(),
        projected.finding_summaries(),
        projected.coverage_rows(),
    )
}

pub fn project_private_rows_with_resource_metadata<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    let projected = project_view_with_resource_metadata(view, resource_metadata)?;
    materialize_rows(
        projected.resource_rows(),
        projected.finding_rows(),
        projected.finding_summaries(),
        projected.coverage_rows(),
    )
}

fn materialize_rows<'data>(
    resource_rows: impl Iterator<Item = ParquetResourceRow<'data>>,
    finding_rows: impl Iterator<Item = ParquetFindingRow<'data>>,
    finding_summaries: impl Iterator<Item = ParquetFindingSummaryRow<'data>>,
    coverage_rows: impl Iterator<Item = ParquetCoverageRow<'data>>,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    let resource_rows = collect_bounded(SchemaFamily::Resource, resource_rows)?;
    let finding_rows = collect_bounded(SchemaFamily::Finding, finding_rows)?;
    let finding_summaries = collect_bounded(SchemaFamily::FindingSummary, finding_summaries)?;
    let coverage_rows = collect_bounded(SchemaFamily::Coverage, coverage_rows)?;
    Ok(ParquetPrivateRowsBatch {
        resource_rows,
        finding_rows,
        finding_summaries,
        coverage_rows,
    })
}

fn collect_bounded<T>(
    family: SchemaFamily,
    rows: impl Iterator<Item = T>,
) -> Result<Vec<T>, ParquetRowsError> {
    let (lower, upper) = rows.size_hint();
    if lower > MAX_PARQUET_BATCH_ROWS {
        return Err(batch_too_large(family, lower).into());
    }
    let capacity = upper
        .filter(|upper| *upper == lower)
        .unwrap_or(lower)
        .min(MAX_PARQUET_BATCH_ROWS);
    let mut result = Vec::new();
    result
        .try_reserve_exact(capacity)
        .map_err(|_| ParquetRowsError::Allocation { family })?;
    for row in rows {
        let Some(next_count) = result.len().checked_add(1) else {
            return Err(ParquetRowsError::RowCountOverflow { family });
        };
        if !decision::batch_row_count_admitted(next_count, MAX_PARQUET_BATCH_ROWS) {
            return Err(batch_too_large(family, next_count).into());
        }
        if result.len() == result.capacity() {
            result
                .try_reserve(1)
                .map_err(|_| ParquetRowsError::Allocation { family })?;
        }
        result.push(row);
    }
    Ok(result)
}

fn batch_too_large(family: SchemaFamily, count: usize) -> SchemaError {
    SchemaError::BatchTooLarge {
        family,
        count,
        max: MAX_PARQUET_BATCH_ROWS,
    }
}
