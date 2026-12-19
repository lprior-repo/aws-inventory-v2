use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, NextAction, ReasonCode, ResourceScope,
    ScopeId,
};
use crate::evidence::view::{
    AssessmentView, ResourceDenominator, ScopeDenominator, SectionStatus, SectionView,
};
use inventory_core::inventory::ResourceKey;
use super::decision;

pub const MAX_SCHEMA_COLUMNS: usize = decision::MAX_SCHEMA_COLUMNS;
pub const MAX_PARQUET_BATCH_ROWS: usize = decision::MAX_PARQUET_BATCH_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParquetSchemaVersion {
    V1,
    V2,
}

impl ParquetSchemaVersion {
    pub const fn number(self) -> u16 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }
}

pub const CURRENT_PARQUET_SCHEMA_VERSION: ParquetSchemaVersion = ParquetSchemaVersion::V2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnType {
    Utf8,
    Binary,
    FixedSizeBinary32,
    Boolean,
    UInt16,
    UInt32,
    UInt64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    name: &'static str,
    data_type: ColumnType,
    nullable: bool,
    unknown_capable: bool,
}

impl Column {
    pub const fn new(
        name: &'static str,
        data_type: ColumnType,
        nullable: bool,
        unknown_capable: bool,
    ) -> Self {
        Self {
            name,
            data_type,
            nullable,
            unknown_capable,
        }
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn data_type(&self) -> ColumnType {
        self.data_type
    }

    pub const fn is_nullable(&self) -> bool {
        self.nullable
    }

    pub const fn is_unknown_capable(&self) -> bool {
        self.unknown_capable
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schema<'a> {
    columns: &'a [Column],
    version: ParquetSchemaVersion,
}

impl<'a> Schema<'a> {
    pub fn try_new(columns: &'a [Column]) -> Result<Self, SchemaError> {
        Self::try_new_version(columns, CURRENT_PARQUET_SCHEMA_VERSION)
    }

    fn try_new_version(
        columns: &'a [Column],
        version: ParquetSchemaVersion,
    ) -> Result<Self, SchemaError> {
        let count_admitted = decision::column_count_admitted(columns.len(), MAX_SCHEMA_COLUMNS);
        if !count_admitted {
            return Err(SchemaError::TooManyColumns {
                count: columns.len(),
                max: MAX_SCHEMA_COLUMNS,
            });
        }
        if let Some(column) = columns
            .iter()
            .find(|column| {
                let admitted = decision::unknown_field_is_nullable(
                    column.nullable,
                    column.unknown_capable,
                );
                !admitted
            })
        {
            return Err(SchemaError::UnknownFieldMustBeNullable {
                field: column.name,
            });
        }
        Ok(Self { columns, version })
    }

    pub const fn version(&self) -> ParquetSchemaVersion {
        self.version
    }

    pub const fn columns(&self) -> &'a [Column] {
        self.columns
    }

    pub fn is_compatible_with(&self, candidate: Schema<'_>) -> bool {
        self.version == candidate.version && self.columns == candidate.columns
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SchemaError {
    #[error("schema has {count} columns; maximum is {max}")]
    TooManyColumns { count: usize, max: usize },
    #[error("unknown-capable Parquet field {field} must be nullable")]
    UnknownFieldMustBeNullable { field: &'static str },
    #[error("{family:?} batch has {count} rows; maximum is {max}")]
    BatchTooLarge {
        family: SchemaFamily,
        count: usize,
        max: usize,
    },
    #[error("resource metadata must exactly match covered resources in order")]
    ResourceMetadataMismatch,
    #[error("column {column} in {family:?} has no typed projection")]
    UnmappedColumn {
        family: SchemaFamily,
        column: &'static str,
    },
    #[error("row count overflow in {family:?} column {column}")]
    CountOverflow {
        family: SchemaFamily,
        column: &'static str,
    },
    #[error("schema specification version {spec:?} does not match family versions {resource:?}, {finding:?}, {finding_summary:?}, {coverage:?}")]
    VersionMismatch {
        spec: ParquetSchemaVersion,
        resource: ParquetSchemaVersion,
        finding: ParquetSchemaVersion,
        finding_summary: ParquetSchemaVersion,
        coverage: ParquetSchemaVersion,
    },
}

const RESOURCE_COLUMNS: [Column; 11] = [
    Column::new("resource.account_id", ColumnType::Utf8, true, true),
    Column::new("resource.region", ColumnType::Utf8, true, true),
    Column::new("resource.kind", ColumnType::Utf8, true, true),
    Column::new("resource.id", ColumnType::Utf8, true, true),
    Column::new("ownership.owner", ColumnType::Utf8, true, true),
    Column::new("ownership.status", ColumnType::Utf8, true, true),
    Column::new("lifecycle.status", ColumnType::Utf8, true, true),
    Column::new("lifecycle.observed_at_ms", ColumnType::UInt64, true, true),
    Column::new("resource.eligibility", ColumnType::Utf8, true, true),
    Column::new("resource.observed", ColumnType::Boolean, false, false),
    Column::new("resource.section_id", ColumnType::Utf8, false, false),
];

const FINDING_COLUMNS_V1: [Column; 19] = [
    Column::new("finding.resource_account_id", ColumnType::Utf8, true, true),
    Column::new("finding.resource_region", ColumnType::Utf8, true, true),
    Column::new("finding.resource_kind", ColumnType::Utf8, true, true),
    Column::new("finding.resource_id", ColumnType::Utf8, true, true),
    Column::new("finding.rule_id", ColumnType::Binary, false, false),
    Column::new("finding.rule_version", ColumnType::Binary, false, false),
    Column::new("finding.subject_key", ColumnType::Binary, false, false),
    Column::new("finding.stable_id", ColumnType::FixedSizeBinary32, false, false),
    Column::new("finding.period", ColumnType::UInt64, false, false),
    Column::new("finding.coverage_class", ColumnType::Utf8, false, false),
    Column::new("finding.reason_code", ColumnType::Utf8, false, false),
    Column::new("finding.confidence_permille", ColumnType::UInt16, false, false),
    Column::new("finding.amount_basis", ColumnType::Utf8, false, false),
    Column::new("finding.amount_micros", ColumnType::UInt64, true, true),
    Column::new("finding.eligibility", ColumnType::Utf8, true, true),
    Column::new("finding.scope_id", ColumnType::Binary, true, true),
    Column::new("finding.evidence_source", ColumnType::Binary, false, false),
    Column::new("finding.observed_at_ms", ColumnType::UInt64, false, false),
    Column::new("finding.next_action", ColumnType::Utf8, false, false),
];

const FINDING_COLUMNS_V2: [Column; 20] = [
    Column::new("finding.resource_account_id", ColumnType::Utf8, true, true),
    Column::new("finding.resource_region", ColumnType::Utf8, true, true),
    Column::new("finding.resource_kind", ColumnType::Utf8, true, true),
    Column::new("finding.resource_id", ColumnType::Utf8, true, true),
    Column::new("finding.rule_id", ColumnType::Binary, false, false),
    Column::new("finding.rule_version", ColumnType::Binary, false, false),
    Column::new("finding.subject_key", ColumnType::Binary, false, false),
    Column::new("finding.stable_id", ColumnType::FixedSizeBinary32, false, false),
    Column::new("finding.period", ColumnType::UInt64, false, false),
    Column::new("finding.coverage_class", ColumnType::Utf8, false, false),
    Column::new("finding.reason_code", ColumnType::Utf8, false, false),
    Column::new("finding.confidence_permille", ColumnType::UInt16, false, false),
    Column::new("finding.amount_basis", ColumnType::Utf8, false, false),
    Column::new("finding.amount_micros", ColumnType::UInt64, true, true),
    Column::new("finding.eligibility", ColumnType::Utf8, true, true),
    Column::new("finding.scope_id", ColumnType::Binary, true, true),
    Column::new("finding.evidence_source", ColumnType::Binary, false, false),
    Column::new("finding.observed_at_ms", ColumnType::UInt64, false, false),
    Column::new("finding.next_action", ColumnType::Utf8, false, false),
    Column::new("finding.section_id", ColumnType::Utf8, false, false),
];

const FINDING_SUMMARY_COLUMNS: [Column; 7] = [
    Column::new("findings.section_id", ColumnType::Utf8, false, false),
    Column::new("findings.count", ColumnType::UInt32, true, true),
    Column::new("findings.fresh_count", ColumnType::UInt32, true, true),
    Column::new("findings.partial_count", ColumnType::UInt32, true, true),
    Column::new("findings.stale_count", ColumnType::UInt32, true, true),
    Column::new("findings.no_coverage_count", ColumnType::UInt32, true, true),
    Column::new("findings.unreadable_count", ColumnType::UInt32, true, true),
];

const COVERAGE_COLUMNS: [Column; 14] = [
    Column::new("coverage.section_id", ColumnType::Utf8, false, false),
    Column::new("coverage.eligible_resources", ColumnType::UInt32, true, true),
    Column::new("coverage.observed_resources", ColumnType::UInt32, true, true),
    Column::new("coverage.default_resources", ColumnType::UInt32, true, true),
    Column::new("coverage.observed_default_resources", ColumnType::UInt32, true, true),
    Column::new("coverage.unknown_resources", ColumnType::UInt32, false, false),
    Column::new("coverage.expected_scopes", ColumnType::UInt32, true, true),
    Column::new("coverage.complete_scopes", ColumnType::UInt32, false, false),
    Column::new("coverage.partial_scopes", ColumnType::UInt32, false, false),
    Column::new("coverage.unavailable_scopes", ColumnType::UInt32, false, false),
    Column::new("coverage.unknown_scopes", ColumnType::UInt32, false, false),
    Column::new("coverage.observed_at_ms", ColumnType::UInt64, false, false),
    Column::new("coverage.complete", ColumnType::Boolean, true, true),
    Column::new("coverage.status", ColumnType::Utf8, true, true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaFamily {
    Resource,
    Finding,
    FindingSummary,
    Coverage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetSchemaSpec {
    version: ParquetSchemaVersion,
    resource: Schema<'static>,
    finding: Schema<'static>,
    finding_summary: Schema<'static>,
    coverage: Schema<'static>,
}

impl ParquetSchemaSpec {
    pub const fn version(&self) -> ParquetSchemaVersion {
        self.version
    }

    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        match family {
            SchemaFamily::Resource => self.resource,
            SchemaFamily::Finding => self.finding,
            SchemaFamily::FindingSummary => self.finding_summary,
            SchemaFamily::Coverage => self.coverage,
        }
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.resource.version() != self.version
            || self.finding.version() != self.version
            || self.finding_summary.version() != self.version
            || self.coverage.version() != self.version
        {
            return Err(SchemaError::VersionMismatch {
                spec: self.version,
                resource: self.resource.version(),
                finding: self.finding.version(),
                finding_summary: self.finding_summary.version(),
                coverage: self.coverage.version(),
            });
        }
        Schema::try_new_version(self.resource.columns(), self.version)?;
        Schema::try_new_version(self.finding.columns(), self.version)?;
        Schema::try_new_version(self.finding_summary.columns(), self.version)?;
        Schema::try_new_version(self.coverage.columns(), self.version)?;
        Ok(())
    }
}

pub const PARQUET_SCHEMA_V1: ParquetSchemaSpec = ParquetSchemaSpec {
    version: ParquetSchemaVersion::V1,
    resource: Schema { columns: &RESOURCE_COLUMNS, version: ParquetSchemaVersion::V1 },
    finding: Schema { columns: &FINDING_COLUMNS_V1, version: ParquetSchemaVersion::V1 },
    finding_summary: Schema { columns: &FINDING_SUMMARY_COLUMNS, version: ParquetSchemaVersion::V1 },
    coverage: Schema { columns: &COVERAGE_COLUMNS, version: ParquetSchemaVersion::V1 },
};

pub const PARQUET_SCHEMA_V2: ParquetSchemaSpec = ParquetSchemaSpec {
    version: ParquetSchemaVersion::V2,
    resource: Schema { columns: &RESOURCE_COLUMNS, version: ParquetSchemaVersion::V2 },
    finding: Schema { columns: &FINDING_COLUMNS_V2, version: ParquetSchemaVersion::V2 },
    finding_summary: Schema { columns: &FINDING_SUMMARY_COLUMNS, version: ParquetSchemaVersion::V2 },
    coverage: Schema { columns: &COVERAGE_COLUMNS, version: ParquetSchemaVersion::V2 },
};

pub const CURRENT_PARQUET_SCHEMA: ParquetSchemaSpec = PARQUET_SCHEMA_V2;
pub const RESOURCE_SCHEMA: Schema<'static> = CURRENT_PARQUET_SCHEMA.resource;
pub const FINDING_SCHEMA: Schema<'static> = CURRENT_PARQUET_SCHEMA.finding;
pub const FINDING_SUMMARY_SCHEMA: Schema<'static> = CURRENT_PARQUET_SCHEMA.finding_summary;
pub const COVERAGE_SCHEMA: Schema<'static> = CURRENT_PARQUET_SCHEMA.coverage;

#[derive(Clone, Copy, Debug)]
pub struct ParquetBatch<'view, 'data> {
    view: &'view AssessmentView<'data>,
    resource_metadata: Option<&'view [ParquetResourceMetadata<'data>]>,
}

fn count_batch_rows<T>(
    family: SchemaFamily,
    mut rows: impl Iterator<Item = T>,
) -> Result<(), SchemaError> {
    let count = rows
        .try_fold(0usize, |count, _| count.checked_add(1))
        .ok_or(SchemaError::CountOverflow {
            family,
            column: "row_count",
        })?;
    let admitted = decision::batch_row_count_admitted(count, MAX_PARQUET_BATCH_ROWS);
    if !admitted {
        return Err(SchemaError::BatchTooLarge {
            family,
            count,
            max: MAX_PARQUET_BATCH_ROWS,
        });
    }
    Ok(())
}

fn validate_batch_rows(view: &AssessmentView<'_>) -> Result<(), SchemaError> {
    let sections = view.sections();
    validate_resource_and_finding_rows(sections)?;
    validate_section_rows(sections)
}

fn validate_resource_and_finding_rows(
    sections: &[SectionView<'_>],
) -> Result<(), SchemaError> {
    count_batch_rows(
        SchemaFamily::Resource,
        sections.iter().flat_map(|section| section.resource_coverage()),
    )?;
    count_batch_rows(
        SchemaFamily::Finding,
        sections.iter().flat_map(|section| section.findings()),
    )
}

fn validate_section_rows(sections: &[SectionView<'_>]) -> Result<(), SchemaError> {
    count_batch_rows(SchemaFamily::FindingSummary, sections.iter())?;
    count_batch_rows(SchemaFamily::Coverage, sections.iter())
}

pub fn project_view<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ParquetBatch<'view, 'data>, SchemaError> {
    CURRENT_PARQUET_SCHEMA.validate()?;
    validate_batch_rows(view)?;
    Ok(ParquetBatch {
        view,
        resource_metadata: None,
    })
}

pub fn project_view_with_resource_metadata<'view, 'data>(
    view: &'view AssessmentView<'data>,
    resource_metadata: &'view [ParquetResourceMetadata<'data>],
) -> Result<ParquetBatch<'view, 'data>, SchemaError> {
    CURRENT_PARQUET_SCHEMA.validate()?;
    validate_batch_rows(view)?;
    let covered_resources = view
        .sections()
        .iter()
        .flat_map(|section| section.resource_coverage())
        .map(|coverage| coverage.resource());
    if !covered_resources
        .zip(resource_metadata.iter())
        .all(|(resource, metadata)| {
            resource == metadata.resource
                && metadata.account_id.is_none_or(|value| value == resource.account.as_str())
                && metadata.region.is_none_or(|value| value == resource.region.as_str())
                && metadata.kind.is_none_or(|value| value == resource.kind.as_str())
                && metadata.id.is_none_or(|value| value == resource.id.as_str())
        })
        || view
            .sections()
            .iter()
            .flat_map(|section| section.resource_coverage())
            .count()
            != resource_metadata.len()
    {
        return Err(SchemaError::ResourceMetadataMismatch);
    }
    Ok(ParquetBatch {
        view,
        resource_metadata: Some(resource_metadata),
    })
}

impl<'view, 'data> ParquetBatch<'view, 'data> {
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        CURRENT_PARQUET_SCHEMA.schema(family)
    }

    pub fn resource_rows(&self) -> impl Iterator<Item = ParquetResourceRow<'data>> + '_ {
        self.view
            .sections()
            .iter()
            .flat_map(|section| {
                section
                    .resource_coverage()
                    .iter()
                    .map(move |coverage| (section, coverage))
            })
            .enumerate()
            .map(|(index, (section, coverage))| {
                let metadata = self.resource_metadata.and_then(|rows| rows.get(index));
                let resource = coverage.resource();
                ParquetResourceRow {
                    section_id: section.id(),
                    resource,
                    account_id: resource.account.as_str(),
                    region: resource.region.as_str(),
                    kind: resource.kind.as_str(),
                    id: resource.id.as_str(),
                    eligibility: known_eligibility(coverage.eligibility()),
                    observed: coverage.observed(),
                    owner: metadata.and_then(|row| row.owner),
                    ownership_status: metadata.and_then(|row| row.ownership_status),
                    lifecycle_status: metadata.and_then(|row| row.lifecycle_status),
                    lifecycle_observed_at_ms: metadata.and_then(|row| row.lifecycle_observed_at_ms),
                }
            })
    }

    pub fn finding_rows(&self) -> impl Iterator<Item = ParquetFindingRow<'data>> + '_ {
        self.view.sections().iter().flat_map(|section| {
            let section_id: &'data str = section.id();
            section.findings().iter().map(move |finding| ParquetFindingRow {
                section_id,
                finding: *finding,
            })
        })
    }

    pub fn finding_summaries(&self) -> impl Iterator<Item = ParquetFindingSummaryRow<'data>> + '_ {
        self.view
            .sections()
            .iter()
            .map(ParquetFindingSummaryRow::from_section)
    }

    pub fn coverage_rows(&self) -> impl Iterator<Item = ParquetCoverageRow<'data>> + '_ {
        self.view
            .sections()
            .iter()
            .map(ParquetCoverageRow::from_section)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetFindingSummaryRow<'a> {
    section_id: &'a str,
    count: Option<u32>,
    fresh_count: Option<u32>,
    partial_count: Option<u32>,
    stale_count: Option<u32>,
    no_coverage_count: Option<u32>,
    unreadable_count: Option<u32>,
}

impl<'a> ParquetFindingSummaryRow<'a> {
    fn from_section(section: &SectionView<'a>) -> Self {
        let verified = section.is_green();
        let count = |predicate: fn(CoverageClass) -> bool| {
            let count = count_findings(section, predicate)?;
            (verified || count > 0).then_some(count)
        };
        Self {
            section_id: section.id(),
            count: count(|_| true),
            fresh_count: count(|value| value == CoverageClass::Fresh),
            partial_count: count(|value| value == CoverageClass::Partial),
            stale_count: count(|value| value == CoverageClass::Stale),
            no_coverage_count: count(|value| value == CoverageClass::NoCoverage),
            unreadable_count: count(|value| value == CoverageClass::Unreadable),
        }
    }

    pub const fn section_id(&self) -> &'a str { self.section_id }
    pub const fn count(&self) -> Option<u32> { self.count }
    pub const fn fresh_count(&self) -> Option<u32> { self.fresh_count }
    pub const fn partial_count(&self) -> Option<u32> { self.partial_count }
    pub const fn stale_count(&self) -> Option<u32> { self.stale_count }
    pub const fn no_coverage_count(&self) -> Option<u32> { self.no_coverage_count }
    pub const fn unreadable_count(&self) -> Option<u32> { self.unreadable_count }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetCoverageRow<'a> {
    section_id: &'a str,
    eligible_resources: Option<u32>,
    observed_resources: Option<u32>,
    default_resources: Option<u32>,
    observed_default_resources: Option<u32>,
    unknown_resources: u32,
    expected_scopes: Option<u32>,
    complete_scopes: u32,
    partial_scopes: u32,
    unavailable_scopes: u32,
    unknown_scopes: u32,
    observed_at_ms: u64,
    complete: Option<bool>,
    status: Option<&'static str>,
}

impl<'a> ParquetCoverageRow<'a> {
    fn from_section(section: &SectionView<'a>) -> Self {
        let denominators_known = matches!(section.eligible_resources(), ResourceDenominator::Known { .. })
            && matches!(section.default_resources(), ResourceDenominator::Known { .. })
            && matches!(section.expected_scopes(), ScopeDenominator::Known { .. });
        Self {
            section_id: section.id(),
            eligible_resources: resource_total(section.eligible_resources()),
            observed_resources: section.observed_resources(),
            default_resources: resource_total(section.default_resources()),
            observed_default_resources: section.observed_default_resources(),
            unknown_resources: section.unknown_resources(),
            expected_scopes: scope_total(section.expected_scopes()),
            complete_scopes: section.complete_scopes(),
            partial_scopes: section.partial_scopes(),
            unavailable_scopes: section.unavailable_scopes(),
            unknown_scopes: section.unknown_scopes(),
            observed_at_ms: section.observed_at_ms(),
            complete: denominators_known.then(|| section.coverage_complete()),
            status: section_status(section.status()),
        }
    }

    pub const fn section_id(&self) -> &'a str { self.section_id }
    pub const fn eligible_resources(&self) -> Option<u32> { self.eligible_resources }
    pub const fn observed_resources(&self) -> Option<u32> { self.observed_resources }
    pub const fn default_resources(&self) -> Option<u32> { self.default_resources }
    pub const fn observed_default_resources(&self) -> Option<u32> { self.observed_default_resources }
    pub const fn unknown_resources(&self) -> u32 { self.unknown_resources }
    pub const fn expected_scopes(&self) -> Option<u32> { self.expected_scopes }
    pub const fn complete_scopes(&self) -> u32 { self.complete_scopes }
    pub const fn partial_scopes(&self) -> u32 { self.partial_scopes }
    pub const fn unavailable_scopes(&self) -> u32 { self.unavailable_scopes }
    pub const fn unknown_scopes(&self) -> u32 { self.unknown_scopes }
    pub const fn observed_at_ms(&self) -> u64 { self.observed_at_ms }
    pub const fn complete(&self) -> Option<bool> { self.complete }
    pub const fn status(&self) -> Option<&'static str> { self.status }
}

fn count_findings(
    section: &SectionView<'_>,
    predicate: impl Fn(CoverageClass) -> bool,
) -> Option<u32> {
    section.findings().iter().try_fold(0u32, |count, finding| {
        if predicate(finding.coverage_class()) {
            count.checked_add(1)
        } else {
            Some(count)
        }
    })
}

fn resource_total(value: ResourceDenominator) -> Option<u32> {
    match value {
        ResourceDenominator::Known { eligible, .. } => Some(eligible),
        ResourceDenominator::Unknown => None,
    }
}

fn scope_total(value: ScopeDenominator) -> Option<u32> {
    match value {
        ScopeDenominator::Known { expected } => Some(expected),
        ScopeDenominator::Unknown => None,
    }
}

fn known_eligibility(value: Eligibility) -> Option<Eligibility> {
    match value {
        Eligibility::Unknown => None,
        known => Some(known),
    }
}

fn section_status(value: SectionStatus) -> Option<&'static str> {
    match value {
        SectionStatus::Unknown => None,
        SectionStatus::Complete => Some("complete"),
        SectionStatus::Partial => Some("partial"),
        SectionStatus::Unavailable => Some("unavailable"),
    }
}

mod statistics;

pub use statistics::{
    ColumnStatistics, ParquetFamilyStatistics, ParquetReportPlan, prepare_report,
    prepare_report_with_resource_metadata,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceIdentityMetadata<'a> {
    account_id: Option<&'a str>,
    region: Option<&'a str>,
    kind: Option<&'a str>,
    id: Option<&'a str>,
}

impl<'a> ResourceIdentityMetadata<'a> {
    pub const fn new(
        account_id: Option<&'a str>,
        region: Option<&'a str>,
        kind: Option<&'a str>,
        id: Option<&'a str>,
    ) -> Self {
        Self { account_id, region, kind, id }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceLifecycleMetadata<'a> {
    owner: Option<&'a str>,
    ownership_status: Option<&'a str>,
    lifecycle_status: Option<&'a str>,
    lifecycle_observed_at_ms: Option<u64>,
}

impl<'a> ResourceLifecycleMetadata<'a> {
    pub const fn new(
        owner: Option<&'a str>,
        ownership_status: Option<&'a str>,
        lifecycle_status: Option<&'a str>,
        lifecycle_observed_at_ms: Option<u64>,
    ) -> Self {
        Self { owner, ownership_status, lifecycle_status, lifecycle_observed_at_ms }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetResourceMetadata<'a> {
    resource: &'a ResourceKey,
    account_id: Option<&'a str>,
    region: Option<&'a str>,
    kind: Option<&'a str>,
    id: Option<&'a str>,
    owner: Option<&'a str>,
    ownership_status: Option<&'a str>,
    lifecycle_status: Option<&'a str>,
    lifecycle_observed_at_ms: Option<u64>,
}

impl<'a> ParquetResourceMetadata<'a> {
    pub const fn new(
        resource: &'a ResourceKey,
        identity: ResourceIdentityMetadata<'a>,
        lifecycle: ResourceLifecycleMetadata<'a>,
    ) -> Self {
        Self {
            resource,
            account_id: identity.account_id,
            region: identity.region,
            kind: identity.kind,
            id: identity.id,
            owner: lifecycle.owner,
            ownership_status: lifecycle.ownership_status,
            lifecycle_status: lifecycle.lifecycle_status,
            lifecycle_observed_at_ms: lifecycle.lifecycle_observed_at_ms,
        }
    }

    pub const fn resource(&self) -> &'a ResourceKey {
        self.resource
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParquetResourceRow<'a> {
    section_id: &'a str,
    resource: &'a ResourceKey,
    account_id: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
    eligibility: Option<Eligibility>,
    observed: bool,
    owner: Option<&'a str>,
    ownership_status: Option<&'a str>,
    lifecycle_status: Option<&'a str>,
    lifecycle_observed_at_ms: Option<u64>,
}

impl<'a> ParquetResourceRow<'a> {
    pub const fn section_id(&self) -> &'a str { self.section_id }
    pub const fn resource(&self) -> &'a ResourceKey { self.resource }
    pub const fn account_id(&self) -> &'a str { self.account_id }
    pub const fn region(&self) -> &'a str { self.region }
    pub const fn kind(&self) -> &'a str { self.kind }
    pub const fn id(&self) -> &'a str { self.id }
    pub const fn owner(&self) -> Option<&'a str> { self.owner }
    pub const fn ownership_status(&self) -> Option<&'a str> { self.ownership_status }
    pub const fn lifecycle_status(&self) -> Option<&'a str> { self.lifecycle_status }
    pub const fn lifecycle_observed_at_ms(&self) -> Option<u64> { self.lifecycle_observed_at_ms }
    pub const fn eligibility(&self) -> Option<Eligibility> { self.eligibility }
    pub const fn observed(&self) -> bool { self.observed }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParquetFindingRow<'a> {
    section_id: &'a str,
    finding: crate::evidence::view::FindingView<'a>,
}

impl<'a> ParquetFindingRow<'a> {
    pub const fn section_id(&self) -> &'a str { self.section_id }
    pub fn resource(&self) -> &'a ResourceKey { self.finding.resource() }
    pub fn resource_account_id(&self) -> &'a str { self.resource().account.as_str() }
    pub fn resource_region(&self) -> &'a str { self.resource().region.as_str() }
    pub fn resource_kind(&self) -> &'a str { self.resource().kind.as_str() }
    pub fn resource_id(&self) -> &'a str { self.resource().id.as_str() }
    pub fn finding(&self) -> &'a Finding { self.finding.finding() }
    pub fn rule_id(&self) -> &'a [u8] { self.finding.finding().rule_id() }
    pub fn rule_version(&self) -> &'a [u8] { self.finding.finding().rule_version() }
    pub fn subject_key(&self) -> &'a [u8] { self.finding.finding().subject_key() }
    pub fn stable_id(&self) -> [u8; 32] { *self.finding.stable_id().as_bytes() }
    pub fn period(&self) -> u64 { self.finding.finding().period() }
    pub fn coverage_class(&self) -> CoverageClass { self.finding.coverage_class() }
    pub fn reason_code(&self) -> ReasonCode { self.finding.finding().envelope().reason_code() }
    pub fn confidence_permille(&self) -> u16 { self.finding.finding().envelope().confidence_permille() }
    pub fn amount_basis(&self) -> AmountBasis { self.finding.amount_basis() }
    pub fn amount_micros(&self) -> Option<u64> {
        match self.amount_basis() {
            AmountBasis::Gross { usd_micros }
            | AmountBasis::Incremental { usd_micros }
            | AmountBasis::Uncertain { usd_micros } => Some(usd_micros),
            AmountBasis::KnownZero => Some(0),
            AmountBasis::Absent => None,
        }
    }
    pub fn eligibility(&self) -> Option<Eligibility> {
        known_eligibility(self.finding.finding().selected_context().eligibility())
    }
    pub fn scope_id(&self) -> Option<ScopeId> {
        match self.finding.finding().selected_context().scope() {
            ResourceScope::Known(scope) => Some(scope),
            ResourceScope::Unknown => None,
        }
    }
    pub fn evidence_source(&self) -> &'a [u8] { self.finding.finding().evidence_source() }
    pub fn observed_at_ms(&self) -> u64 { self.finding.finding().envelope().observed_at_ms() }
    pub fn next_action(&self) -> NextAction { self.finding.next_action() }
}
