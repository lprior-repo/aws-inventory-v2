use super::decision;
use super::schema::{
    CURRENT_PARQUET_SCHEMA_VERSION, MAX_PARQUET_BATCH_ROWS, ParquetBatch, ParquetCoverageRow,
    ParquetFindingRow, ParquetFindingSummaryRow, ParquetResourceMetadata, ParquetResourceRow,
    ParquetSchemaVersion, Schema, SchemaError, SchemaFamily, project_view_for_version,
    project_view_with_resource_metadata_for_version,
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

fn project_for_audience<'data>(
    audience: ParquetRowsAudience,
    project: impl FnOnce() -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError>,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    match audience {
        ParquetRowsAudience::Private if decision::private_projection_admitted(true) => project(),
        ParquetRowsAudience::ShareSafe if !decision::private_projection_admitted(false) => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
        ParquetRowsAudience::Private | ParquetRowsAudience::ShareSafe => {
            Err(ParquetRowsError::ShareProjectionUnavailable)
        }
    }
}

pub fn project_rows_for_audience<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    audience: ParquetRowsAudience,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_rows_for_audience_for_version(view, audience, CURRENT_PARQUET_SCHEMA_VERSION)
}

pub fn project_rows_for_audience_for_version<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    audience: ParquetRowsAudience,
    version: ParquetSchemaVersion,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_for_audience(audience, || project_private_rows_for_version(view, version))
}

pub fn project_rows_for_audience_with_resource_metadata<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
    audience: ParquetRowsAudience,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_rows_for_audience_with_resource_metadata_for_version(
        view,
        resource_metadata,
        audience,
        CURRENT_PARQUET_SCHEMA_VERSION,
    )
}

pub fn project_rows_for_audience_with_resource_metadata_for_version<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
    audience: ParquetRowsAudience,
    version: ParquetSchemaVersion,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_for_audience(audience, || {
        project_private_rows_with_resource_metadata_for_version(view, resource_metadata, version)
    })
}

#[derive(Debug)]
pub struct ParquetPrivateRowsBatch<'data> {
    version: ParquetSchemaVersion,
    resource_rows: Vec<ParquetResourceRow<'data>>,
    finding_rows: Vec<ParquetFindingRow<'data>>,
    finding_summaries: Vec<ParquetFindingSummaryRow<'data>>,
    coverage_rows: Vec<ParquetCoverageRow<'data>>,
}

impl<'data> ParquetPrivateRowsBatch<'data> {
    #[must_use]
    pub const fn schema_version(&self) -> ParquetSchemaVersion {
        self.version
    }

    #[must_use]
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        self.version.spec().schema(family)
    }

    read_fields! {
        borrow resource_rows: &[ParquetResourceRow<'data>];
        borrow finding_rows: &[ParquetFindingRow<'data>];
        borrow finding_summaries: &[ParquetFindingSummaryRow<'data>];
        borrow coverage_rows: &[ParquetCoverageRow<'data>];
    }
}

pub fn project_private_rows<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_private_rows_for_version(view, CURRENT_PARQUET_SCHEMA_VERSION)
}

pub fn project_private_rows_for_version<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    version: ParquetSchemaVersion,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    materialize_rows(&project_view_for_version(view, version)?)
}

pub fn project_private_rows_with_resource_metadata<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    project_private_rows_with_resource_metadata_for_version(
        view,
        resource_metadata,
        CURRENT_PARQUET_SCHEMA_VERSION,
    )
}

pub fn project_private_rows_with_resource_metadata_for_version<'data>(
    view: &'_ crate::evidence::view::AssessmentView<'data>,
    resource_metadata: &'_ [ParquetResourceMetadata<'data>],
    version: ParquetSchemaVersion,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    materialize_rows(&project_view_with_resource_metadata_for_version(
        view,
        resource_metadata,
        version,
    )?)
}

fn materialize_rows<'data>(
    projected: &ParquetBatch<'_, 'data>,
) -> Result<ParquetPrivateRowsBatch<'data>, ParquetRowsError> {
    Ok(ParquetPrivateRowsBatch {
        version: projected.schema_version(),
        resource_rows: collect_bounded(SchemaFamily::Resource, projected.resource_rows())?,
        finding_rows: collect_bounded(SchemaFamily::Finding, projected.finding_rows())?,
        finding_summaries: collect_bounded(
            SchemaFamily::FindingSummary,
            projected.finding_summaries(),
        )?,
        coverage_rows: collect_bounded(SchemaFamily::Coverage, projected.coverage_rows())?,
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
        .filter(|item_upper| *item_upper == lower)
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
