use super::decision;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, NextAction, ReasonCode, ResourceScope,
    ScopeId,
};
use crate::evidence::view::{
    AssessmentView, ResourceDenominator, ScopeDenominator, SectionStatus, SectionView,
};
use inventory_core::inventory::ResourceKey;

pub const MAX_SCHEMA_COLUMNS: usize = decision::MAX_SCHEMA_COLUMNS;
pub const MAX_PARQUET_BATCH_ROWS: usize = decision::MAX_PARQUET_BATCH_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParquetSchemaVersion {
    V1,
    V2,
}

impl ParquetSchemaVersion {
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    #[must_use]
    pub const fn spec(self) -> ParquetSchemaSpec {
        match self {
            Self::V1 => PARQUET_SCHEMA_V1,
            Self::V2 => PARQUET_SCHEMA_V2,
        }
    }
}

pub const CURRENT_PARQUET_SCHEMA_VERSION: ParquetSchemaVersion = ParquetSchemaVersion::V1;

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
    new_from_fields!(pub const (
        name: &'static str,
        data_type: ColumnType,
        nullable: bool,
        unknown_capable: bool,
    ));

    read_fields! {
        const_value name: &'static str;
        const_value data_type: ColumnType;
    }

    const fn optional_unknown(name: &'static str, data_type: ColumnType) -> Self {
        Self::new(name, data_type, true, true)
    }

    const fn required_known(name: &'static str, data_type: ColumnType) -> Self {
        Self::new(name, data_type, false, false)
    }

    #[must_use]
    pub const fn is_nullable(&self) -> bool {
        self.nullable
    }

    #[must_use]
    pub const fn is_unknown_capable(&self) -> bool {
        self.unknown_capable
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schema<'a> {
    version: ParquetSchemaVersion,
    columns: &'a [Column],
}

impl<'a> Schema<'a> {
    pub fn try_new(columns: &'a [Column]) -> Result<Self, SchemaError> {
        Self::try_new_for_version(columns, CURRENT_PARQUET_SCHEMA_VERSION)
    }

    fn try_new_for_version(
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
        if let Some(column) = columns.iter().find(|column| {
            let admitted =
                decision::unknown_field_is_nullable(column.nullable, column.unknown_capable);
            !admitted
        }) {
            return Err(SchemaError::UnknownFieldMustBeNullable { field: column.name });
        }
        Ok(Self { version, columns })
    }

    #[must_use]
    pub const fn version(&self) -> ParquetSchemaVersion {
        self.version
    }

    #[must_use]
    pub const fn columns(&self) -> &'a [Column] {
        self.columns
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
}

const RESOURCE_COLUMNS: [Column; 11] = [
    Column::optional_unknown("resource.account_id", ColumnType::Utf8),
    Column::optional_unknown("resource.region", ColumnType::Utf8),
    Column::optional_unknown("resource.kind", ColumnType::Utf8),
    Column::optional_unknown("resource.id", ColumnType::Utf8),
    Column::optional_unknown("ownership.owner", ColumnType::Utf8),
    Column::optional_unknown("ownership.status", ColumnType::Utf8),
    Column::optional_unknown("lifecycle.status", ColumnType::Utf8),
    Column::optional_unknown("lifecycle.observed_at_ms", ColumnType::UInt64),
    Column::optional_unknown("resource.eligibility", ColumnType::Utf8),
    Column::required_known("resource.observed", ColumnType::Boolean),
    Column::required_known("resource.section_id", ColumnType::Utf8),
];

macro_rules! finding_columns {
    ($($extra:expr),* $(,)?) => {
        [
            Column::optional_unknown("finding.resource_account_id", ColumnType::Utf8),
            Column::optional_unknown("finding.resource_region", ColumnType::Utf8),
            Column::optional_unknown("finding.resource_kind", ColumnType::Utf8),
            Column::optional_unknown("finding.resource_id", ColumnType::Utf8),
            Column::required_known("finding.rule_id", ColumnType::Binary),
            Column::required_known("finding.rule_version", ColumnType::Binary),
            Column::required_known("finding.subject_key", ColumnType::Binary),
            Column::required_known("finding.stable_id", ColumnType::FixedSizeBinary32),
            Column::required_known("finding.period", ColumnType::UInt64),
            Column::required_known("finding.coverage_class", ColumnType::Utf8),
            Column::required_known("finding.reason_code", ColumnType::Utf8),
            Column::required_known("finding.confidence_permille", ColumnType::UInt16),
            Column::required_known("finding.amount_basis", ColumnType::Utf8),
            Column::optional_unknown("finding.amount_micros", ColumnType::UInt64),
            Column::optional_unknown("finding.eligibility", ColumnType::Utf8),
            Column::optional_unknown("finding.scope_id", ColumnType::Binary),
            Column::required_known("finding.evidence_source", ColumnType::Binary),
            Column::required_known("finding.observed_at_ms", ColumnType::UInt64),
            Column::required_known("finding.next_action", ColumnType::Utf8),
            $($extra),*
        ]
    };
}

const FINDING_COLUMNS: [Column; 19] = finding_columns!();
const FINDING_COLUMNS_V2: [Column; 20] = finding_columns!(Column::required_known(
    "finding.section_id",
    ColumnType::Utf8
),);

const FINDING_SUMMARY_COLUMNS: [Column; 7] = [
    Column::required_known("findings.section_id", ColumnType::Utf8),
    Column::optional_unknown("findings.count", ColumnType::UInt32),
    Column::optional_unknown("findings.fresh_count", ColumnType::UInt32),
    Column::optional_unknown("findings.partial_count", ColumnType::UInt32),
    Column::optional_unknown("findings.stale_count", ColumnType::UInt32),
    Column::optional_unknown("findings.no_coverage_count", ColumnType::UInt32),
    Column::optional_unknown("findings.unreadable_count", ColumnType::UInt32),
];

const COVERAGE_COLUMNS: [Column; 14] = [
    Column::required_known("coverage.section_id", ColumnType::Utf8),
    Column::optional_unknown("coverage.eligible_resources", ColumnType::UInt32),
    Column::optional_unknown("coverage.observed_resources", ColumnType::UInt32),
    Column::optional_unknown("coverage.default_resources", ColumnType::UInt32),
    Column::optional_unknown("coverage.observed_default_resources", ColumnType::UInt32),
    Column::required_known("coverage.unknown_resources", ColumnType::UInt32),
    Column::optional_unknown("coverage.expected_scopes", ColumnType::UInt32),
    Column::required_known("coverage.complete_scopes", ColumnType::UInt32),
    Column::required_known("coverage.partial_scopes", ColumnType::UInt32),
    Column::required_known("coverage.unavailable_scopes", ColumnType::UInt32),
    Column::required_known("coverage.unknown_scopes", ColumnType::UInt32),
    Column::required_known("coverage.observed_at_ms", ColumnType::UInt64),
    Column::optional_unknown("coverage.complete", ColumnType::Boolean),
    Column::optional_unknown("coverage.status", ColumnType::Utf8),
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
    #[must_use]
    pub const fn version(&self) -> ParquetSchemaVersion {
        self.version
    }

    #[must_use]
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        match family {
            SchemaFamily::Resource => self.resource,
            SchemaFamily::Finding => self.finding,
            SchemaFamily::FindingSummary => self.finding_summary,
            SchemaFamily::Coverage => self.coverage,
        }
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        Schema::try_new_for_version(self.resource.columns(), self.version)?;
        Schema::try_new_for_version(self.finding.columns(), self.version)?;
        Schema::try_new_for_version(self.finding_summary.columns(), self.version)?;
        Schema::try_new_for_version(self.coverage.columns(), self.version)?;
        Ok(())
    }
}

pub const PARQUET_SCHEMA_V1: ParquetSchemaSpec = ParquetSchemaSpec {
    version: ParquetSchemaVersion::V1,
    resource: Schema {
        version: ParquetSchemaVersion::V1,
        columns: &RESOURCE_COLUMNS,
    },
    finding: Schema {
        version: ParquetSchemaVersion::V1,
        columns: &FINDING_COLUMNS,
    },
    finding_summary: Schema {
        version: ParquetSchemaVersion::V1,
        columns: &FINDING_SUMMARY_COLUMNS,
    },
    coverage: Schema {
        version: ParquetSchemaVersion::V1,
        columns: &COVERAGE_COLUMNS,
    },
};

pub const PARQUET_SCHEMA_V2: ParquetSchemaSpec = ParquetSchemaSpec {
    version: ParquetSchemaVersion::V2,
    resource: Schema {
        version: ParquetSchemaVersion::V2,
        columns: &RESOURCE_COLUMNS,
    },
    finding: Schema {
        version: ParquetSchemaVersion::V2,
        columns: &FINDING_COLUMNS_V2,
    },
    finding_summary: Schema {
        version: ParquetSchemaVersion::V2,
        columns: &FINDING_SUMMARY_COLUMNS,
    },
    coverage: Schema {
        version: ParquetSchemaVersion::V2,
        columns: &COVERAGE_COLUMNS,
    },
};

pub const CURRENT_PARQUET_SCHEMA: ParquetSchemaSpec = CURRENT_PARQUET_SCHEMA_VERSION.spec();

#[derive(Clone, Copy, Debug)]
pub struct ParquetBatch<'view, 'data> {
    version: ParquetSchemaVersion,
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

fn validate_resource_and_finding_rows(sections: &[SectionView<'_>]) -> Result<(), SchemaError> {
    count_batch_rows(
        SchemaFamily::Resource,
        sections
            .iter()
            .flat_map(|section| section.resource_coverage()),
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
    project_view_for_version(view, CURRENT_PARQUET_SCHEMA_VERSION)
}

pub fn project_view_for_version<'view, 'data>(
    view: &'view AssessmentView<'data>,
    version: ParquetSchemaVersion,
) -> Result<ParquetBatch<'view, 'data>, SchemaError> {
    version.spec().validate()?;
    validate_batch_rows(view)?;
    Ok(ParquetBatch {
        version,
        view,
        resource_metadata: None,
    })
}

pub fn project_view_with_resource_metadata<'view, 'data>(
    view: &'view AssessmentView<'data>,
    resource_metadata: &'view [ParquetResourceMetadata<'data>],
) -> Result<ParquetBatch<'view, 'data>, SchemaError> {
    project_view_with_resource_metadata_for_version(
        view,
        resource_metadata,
        CURRENT_PARQUET_SCHEMA_VERSION,
    )
}

pub fn project_view_with_resource_metadata_for_version<'view, 'data>(
    view: &'view AssessmentView<'data>,
    resource_metadata: &'view [ParquetResourceMetadata<'data>],
    version: ParquetSchemaVersion,
) -> Result<ParquetBatch<'view, 'data>, SchemaError> {
    version.spec().validate()?;
    validate_batch_rows(view)?;
    let mut metadata = resource_metadata.iter();
    for coverage in view
        .sections()
        .iter()
        .flat_map(|section| section.resource_coverage())
    {
        let resource = coverage.resource();
        let entry = metadata
            .next()
            .ok_or(SchemaError::ResourceMetadataMismatch)?;
        if resource != entry.resource
            || entry
                .account_id
                .is_some_and(|value| value != resource.account.as_str())
            || entry
                .region
                .is_some_and(|value| value != resource.region.as_str())
            || entry
                .kind
                .is_some_and(|value| value != resource.kind.as_str())
            || entry.id.is_some_and(|value| value != resource.id.as_str())
        {
            return Err(SchemaError::ResourceMetadataMismatch);
        }
    }
    if metadata.next().is_some() {
        return Err(SchemaError::ResourceMetadataMismatch);
    }
    Ok(ParquetBatch {
        version,
        view,
        resource_metadata: Some(resource_metadata),
    })
}

impl<'view, 'data> ParquetBatch<'view, 'data> {
    #[must_use]
    pub const fn schema_version(&self) -> ParquetSchemaVersion {
        self.version
    }

    #[must_use]
    pub const fn schema(&self, family: SchemaFamily) -> Schema<'static> {
        self.version.spec().schema(family)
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
            section
                .findings()
                .iter()
                .map(move |finding| ParquetFindingRow {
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

    read_fields! {
        const_value section_id: &'a str;
        const_value count: Option<u32>;
        const_value fresh_count: Option<u32>;
        const_value partial_count: Option<u32>;
        const_value stale_count: Option<u32>;
        const_value no_coverage_count: Option<u32>;
        const_value unreadable_count: Option<u32>;
    }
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
        let denominators_known =
            matches!(
                section.eligible_resources(),
                ResourceDenominator::Known { .. }
            ) && matches!(
                section.default_resources(),
                ResourceDenominator::Known { .. }
            ) && matches!(section.expected_scopes(), ScopeDenominator::Known { .. });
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

    read_fields! {
        const_value section_id: &'a str;
        const_value eligible_resources: Option<u32>;
        const_value observed_resources: Option<u32>;
        const_value default_resources: Option<u32>;
        const_value observed_default_resources: Option<u32>;
        const_value unknown_resources: u32;
        const_value expected_scopes: Option<u32>;
        const_value complete_scopes: u32;
        const_value partial_scopes: u32;
        const_value unavailable_scopes: u32;
        const_value unknown_scopes: u32;
        const_value observed_at_ms: u64;
        const_value complete: Option<bool>;
        const_value status: Option<&'static str>;
    }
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
        known @ (Eligibility::Eligible | Eligibility::DefaultResource) => Some(known),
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
    prepare_report_for_version, prepare_report_with_resource_metadata,
    prepare_report_with_resource_metadata_for_version,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceIdentityMetadata<'a> {
    account_id: Option<&'a str>,
    region: Option<&'a str>,
    kind: Option<&'a str>,
    id: Option<&'a str>,
}

impl<'a> ResourceIdentityMetadata<'a> {
    new_from_fields!(pub const (
        account_id: Option<&'a str>,
        region: Option<&'a str>,
        kind: Option<&'a str>,
        id: Option<&'a str>,
    ));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceLifecycleMetadata<'a> {
    owner: Option<&'a str>,
    ownership_status: Option<&'a str>,
    lifecycle_status: Option<&'a str>,
    lifecycle_observed_at_ms: Option<u64>,
}

impl<'a> ResourceLifecycleMetadata<'a> {
    new_from_fields!(pub const (
        owner: Option<&'a str>,
        ownership_status: Option<&'a str>,
        lifecycle_status: Option<&'a str>,
        lifecycle_observed_at_ms: Option<u64>,
    ));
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
    #[must_use]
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

    #[must_use]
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
    read_fields! {
        const_value section_id: &'a str;
        const_value resource: &'a ResourceKey;
        const_value account_id: &'a str;
        const_value region: &'a str;
        const_value kind: &'a str;
        const_value id: &'a str;
        const_value owner: Option<&'a str>;
        const_value ownership_status: Option<&'a str>;
        const_value lifecycle_status: Option<&'a str>;
        const_value lifecycle_observed_at_ms: Option<u64>;
        const_value eligibility: Option<Eligibility>;
        const_value observed: bool;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParquetFindingRow<'a> {
    section_id: &'a str,
    finding: crate::evidence::view::FindingView<'a>,
}

impl<'a> ParquetFindingRow<'a> {
    #[must_use]
    pub const fn section_id(&self) -> &'a str {
        self.section_id
    }
    #[must_use]
    pub fn resource(&self) -> &'a ResourceKey {
        self.finding.resource()
    }
    #[must_use]
    pub fn resource_account_id(&self) -> &'a str {
        self.resource().account.as_str()
    }
    #[must_use]
    pub fn resource_region(&self) -> &'a str {
        self.resource().region.as_str()
    }
    #[must_use]
    pub fn resource_kind(&self) -> &'a str {
        self.resource().kind.as_str()
    }
    #[must_use]
    pub fn resource_id(&self) -> &'a str {
        self.resource().id.as_str()
    }
    #[must_use]
    pub fn finding(&self) -> &'a Finding {
        self.finding.finding()
    }
    #[must_use]
    pub fn rule_id(&self) -> &'a [u8] {
        self.finding.finding().rule_id()
    }
    #[must_use]
    pub fn rule_version(&self) -> &'a [u8] {
        self.finding.finding().rule_version()
    }
    #[must_use]
    pub fn subject_key(&self) -> &'a [u8] {
        self.finding.finding().subject_key()
    }
    #[must_use]
    pub fn stable_id(&self) -> [u8; 32] {
        *self.finding.stable_id().as_bytes()
    }
    #[must_use]
    pub fn period(&self) -> u64 {
        self.finding.finding().period()
    }
    #[must_use]
    pub fn coverage_class(&self) -> CoverageClass {
        self.finding.coverage_class()
    }
    #[must_use]
    pub fn reason_code(&self) -> ReasonCode {
        self.finding.finding().envelope().reason_code()
    }
    #[must_use]
    pub fn confidence_permille(&self) -> u16 {
        self.finding.finding().envelope().confidence_permille()
    }
    #[must_use]
    pub fn amount_basis(&self) -> AmountBasis {
        self.finding.amount_basis()
    }
    #[must_use]
    pub fn amount_micros(&self) -> Option<u64> {
        match self.amount_basis() {
            AmountBasis::Gross { usd_micros }
            | AmountBasis::Incremental { usd_micros }
            | AmountBasis::Uncertain { usd_micros } => Some(usd_micros),
            AmountBasis::KnownZero => Some(0),
            AmountBasis::Absent => None,
        }
    }
    #[must_use]
    pub fn eligibility(&self) -> Option<Eligibility> {
        known_eligibility(self.finding.finding().selected_context().eligibility())
    }
    #[must_use]
    pub fn scope_id(&self) -> Option<ScopeId> {
        match self.finding.finding().selected_context().scope() {
            ResourceScope::Known(scope) => Some(scope),
            ResourceScope::Unknown => None,
        }
    }
    #[must_use]
    pub fn evidence_source(&self) -> &'a [u8] {
        self.finding.finding().evidence_source()
    }
    #[must_use]
    pub fn observed_at_ms(&self) -> u64 {
        self.finding.finding().envelope().observed_at_ms()
    }
    #[must_use]
    pub fn next_action(&self) -> NextAction {
        self.finding.next_action()
    }
}
