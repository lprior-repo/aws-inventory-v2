use super::{
    AssessmentView, CURRENT_PARQUET_SCHEMA_VERSION, MAX_SCHEMA_COLUMNS, ParquetBatch,
    ParquetCoverageRow, ParquetFindingRow, ParquetFindingSummaryRow, ParquetResourceMetadata,
    ParquetResourceRow, ParquetSchemaVersion, Schema, SchemaError, SchemaFamily,
    project_view_for_version, project_view_with_resource_metadata_for_version,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnStatistics {
    column: &'static str,
    known_rows: usize,
    null_rows: usize,
}

impl ColumnStatistics {
    const EMPTY: Self = Self {
        column: "",
        known_rows: 0,
        null_rows: 0,
    };

    read_fields! {
        const_value column: &'static str;
        const_value known_rows: usize;
        const_value null_rows: usize;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetFamilyStatistics {
    family: SchemaFamily,
    row_count: usize,
    columns: [ColumnStatistics; MAX_SCHEMA_COLUMNS],
    column_count: usize,
}

impl ParquetFamilyStatistics {
    read_fields! {
        const_value family: SchemaFamily;
        const_value row_count: usize;
    }

    #[must_use]
    pub fn columns(&self) -> &[ColumnStatistics] {
        match self.columns.get(..self.column_count) {
            Some(columns) => columns,
            None => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetReportPlan {
    schema_version: ParquetSchemaVersion,
    resource: ParquetFamilyStatistics,
    finding: ParquetFamilyStatistics,
    finding_summary: ParquetFamilyStatistics,
    coverage: ParquetFamilyStatistics,
}

impl ParquetReportPlan {
    #[must_use]
    pub const fn schema_version(&self) -> ParquetSchemaVersion {
        self.schema_version
    }

    #[must_use]
    pub const fn statistics(&self, family: SchemaFamily) -> &ParquetFamilyStatistics {
        match family {
            SchemaFamily::Resource => &self.resource,
            SchemaFamily::Finding => &self.finding,
            SchemaFamily::FindingSummary => &self.finding_summary,
            SchemaFamily::Coverage => &self.coverage,
        }
    }

    #[must_use]
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        self.schema_version.spec().schema(family)
    }
}

pub fn prepare_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ParquetReportPlan, SchemaError> {
    prepare_report_for_version(view, CURRENT_PARQUET_SCHEMA_VERSION)
}

pub fn prepare_report_for_version<'view, 'data>(
    view: &'view AssessmentView<'data>,
    version: ParquetSchemaVersion,
) -> Result<ParquetReportPlan, SchemaError> {
    let batch = project_view_for_version(view, version)?;
    prepare_projected_batch(&batch)
}

pub fn prepare_report_with_resource_metadata<'view, 'data>(
    view: &'view AssessmentView<'data>,
    resource_metadata: &'view [ParquetResourceMetadata<'data>],
) -> Result<ParquetReportPlan, SchemaError> {
    prepare_report_with_resource_metadata_for_version(
        view,
        resource_metadata,
        CURRENT_PARQUET_SCHEMA_VERSION,
    )
}

pub fn prepare_report_with_resource_metadata_for_version<'view, 'data>(
    view: &'view AssessmentView<'data>,
    resource_metadata: &'view [ParquetResourceMetadata<'data>],
    version: ParquetSchemaVersion,
) -> Result<ParquetReportPlan, SchemaError> {
    let batch = project_view_with_resource_metadata_for_version(view, resource_metadata, version)?;
    prepare_projected_batch(&batch)
}

fn prepare_projected_batch(batch: &ParquetBatch<'_, '_>) -> Result<ParquetReportPlan, SchemaError> {
    let resource = collect_statistics(
        SchemaFamily::Resource,
        &batch.schema(SchemaFamily::Resource),
        batch.resource_rows(),
        resource_column_known,
    )?;
    let finding = collect_statistics(
        SchemaFamily::Finding,
        &batch.schema(SchemaFamily::Finding),
        batch.finding_rows(),
        finding_column_known,
    )?;
    let finding_summary = collect_statistics(
        SchemaFamily::FindingSummary,
        &batch.schema(SchemaFamily::FindingSummary),
        batch.finding_summaries(),
        summary_column_known,
    )?;
    let coverage = collect_statistics(
        SchemaFamily::Coverage,
        &batch.schema(SchemaFamily::Coverage),
        batch.coverage_rows(),
        coverage_column_known,
    )?;
    Ok(ParquetReportPlan {
        schema_version: batch.schema_version(),
        resource,
        finding,
        finding_summary,
        coverage,
    })
}

fn collect_statistics<T>(
    family: SchemaFamily,
    schema: &Schema<'static>,
    rows: impl Iterator<Item = T>,
    is_known: impl Fn(&T, &str) -> Option<bool>,
) -> Result<ParquetFamilyStatistics, SchemaError> {
    let mut columns = [ColumnStatistics::EMPTY; MAX_SCHEMA_COLUMNS];
    for (index, column) in schema.columns().iter().enumerate() {
        let Some(statistic) = columns.get_mut(index) else {
            return Err(SchemaError::TooManyColumns {
                count: index.saturating_add(1),
                max: MAX_SCHEMA_COLUMNS,
            });
        };
        statistic.column = column.name();
    }
    let mut row_count = 0usize;
    for row in rows {
        row_count = row_count.checked_add(1).ok_or(SchemaError::CountOverflow {
            family,
            column: "row_count",
        })?;
        accumulate_row(family, schema, &mut columns, &row, &is_known)?;
    }
    Ok(ParquetFamilyStatistics {
        family,
        row_count,
        columns,
        column_count: schema.columns().len(),
    })
}

fn accumulate_row<T>(
    family: SchemaFamily,
    schema: &Schema<'static>,
    columns: &mut [ColumnStatistics],
    row: &T,
    is_known: &impl Fn(&T, &str) -> Option<bool>,
) -> Result<(), SchemaError> {
    for (index, column) in schema.columns().iter().enumerate() {
        let Some(statistic) = columns.get_mut(index) else {
            return Err(SchemaError::UnmappedColumn {
                family,
                column: column.name(),
            });
        };
        let known = is_known(row, column.name()).ok_or_else(|| SchemaError::UnmappedColumn {
            family,
            column: column.name(),
        })?;
        let count = if known {
            &mut statistic.known_rows
        } else {
            &mut statistic.null_rows
        };
        *count = count
            .checked_add(1)
            .ok_or_else(|| SchemaError::CountOverflow {
                family,
                column: column.name(),
            })?;
    }
    Ok(())
}

fn resource_column_known(row: &ParquetResourceRow<'_>, name: &str) -> Option<bool> {
    match name {
        "resource.account_id" | "resource.region" | "resource.kind" | "resource.id" => Some(true),
        "ownership.owner" => Some(row.owner().is_some()),
        "ownership.status" => Some(row.ownership_status().is_some()),
        "lifecycle.status" => Some(row.lifecycle_status().is_some()),
        "lifecycle.observed_at_ms" => Some(row.lifecycle_observed_at_ms().is_some()),
        "resource.eligibility" => Some(row.eligibility().is_some()),
        "resource.observed" | "resource.section_id" => Some(true),
        _ => None,
    }
}

fn finding_column_known(row: &ParquetFindingRow<'_>, name: &str) -> Option<bool> {
    match name {
        "finding.resource_account_id"
        | "finding.resource_region"
        | "finding.resource_kind"
        | "finding.resource_id" => Some(true),
        "finding.rule_id"
        | "finding.rule_version"
        | "finding.subject_key"
        | "finding.stable_id"
        | "finding.period"
        | "finding.coverage_class"
        | "finding.reason_code"
        | "finding.confidence_permille"
        | "finding.amount_basis"
        | "finding.evidence_source"
        | "finding.observed_at_ms"
        | "finding.next_action"
        | "finding.section_id" => Some(true),
        "finding.amount_micros" => Some(row.amount_micros().is_some()),
        "finding.eligibility" => Some(row.eligibility().is_some()),
        "finding.scope_id" => Some(row.scope_id().is_some()),
        _ => None,
    }
}

fn summary_column_known(row: &ParquetFindingSummaryRow<'_>, name: &str) -> Option<bool> {
    match name {
        "findings.section_id" => Some(true),
        "findings.count" => Some(row.count().is_some()),
        "findings.fresh_count" => Some(row.fresh_count().is_some()),
        "findings.partial_count" => Some(row.partial_count().is_some()),
        "findings.stale_count" => Some(row.stale_count().is_some()),
        "findings.no_coverage_count" => Some(row.no_coverage_count().is_some()),
        "findings.unreadable_count" => Some(row.unreadable_count().is_some()),
        _ => None,
    }
}

fn coverage_column_known(row: &ParquetCoverageRow<'_>, name: &str) -> Option<bool> {
    match name {
        "coverage.section_id"
        | "coverage.unknown_resources"
        | "coverage.complete_scopes"
        | "coverage.partial_scopes"
        | "coverage.unavailable_scopes"
        | "coverage.unknown_scopes"
        | "coverage.observed_at_ms" => Some(true),
        "coverage.eligible_resources" => Some(row.eligible_resources().is_some()),
        "coverage.observed_resources" => Some(row.observed_resources().is_some()),
        "coverage.default_resources" => Some(row.default_resources().is_some()),
        "coverage.observed_default_resources" => Some(row.observed_default_resources().is_some()),
        "coverage.expected_scopes" => Some(row.expected_scopes().is_some()),
        "coverage.complete" => Some(row.complete().is_some()),
        "coverage.status" => Some(row.status().is_some()),
        _ => None,
    }
}
