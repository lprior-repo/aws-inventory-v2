mod decision;
mod mapping;

use super::q01::{self, Confidence, KindState, Provenance, QueryError, RelationError, Scope};
use crate::snapshot::snap::Snapshot;
use decision::{
    MAPPING_VERSION, MAX_MAPPING_FIELDS, MAX_PAGES, MAX_PROJECTED_STRING_BYTES, MAX_SOURCE_FIELDS,
    MAX_UNKNOWN_FIELDS, ProjectedValue,
};
use inventory_core::{
    catalog::{Catalog, runtime::RuntimeCatalog},
    inventory::{AccountId, Kind, Region, ResourceId},
    record::{FieldId, KeyRef, MapRef, RecordError, ValueRef},
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::{error::Error, fmt};
use tokio_util::sync::CancellationToken;

pub use decision::{FieldState, ProjectionStatus};

pub const MAX_ROWS: usize = q01::MAX_PAGE_SIZE;
pub const MAPPING_V1: u16 = MAPPING_VERSION;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceKind {
    Ec2Instance,
    Ec2Volume,
    RdsInstance,
    LambdaFunction,
    S3Bucket,
    Vpc,
    LoadBalancer,
}

impl ServiceKind {
    fn source_shape(self) -> &'static str {
        match self {
            Self::Ec2Instance => "Instance",
            Self::Ec2Volume => "Volume",
            Self::Vpc => "Vpc",
            Self::RdsInstance => "DBInstance",
            Self::LambdaFunction => "FunctionConfiguration",
            Self::S3Bucket => "Bucket",
            Self::LoadBalancer => "LoadBalancer",
        }
    }

    fn mapping_scalar_matches(self, field: FieldType, target: &str) -> bool {
        matches!(
            (field, target),
            (FieldType::Text, "string")
                | (FieldType::Text, "enum")
                | (FieldType::Integer, "integer")
                | (FieldType::Integer, "long")
                | (FieldType::Boolean, "boolean")
                | (FieldType::Timestamp, "timestamp")
        )
    }

    pub fn source_kind(self) -> &'static str {
        match self {
            Self::Ec2Instance => "AWS::EC2::Instance",
            Self::Ec2Volume => "AWS::EC2::Volume",
            Self::RdsInstance => "AWS::RDS::DBInstance",
            Self::LambdaFunction => "AWS::Lambda::Function",
            Self::S3Bucket => "AWS::S3::Bucket",
            Self::Vpc => "AWS::EC2::VPC",
            Self::LoadBalancer => "AWS::ElasticLoadBalancingV2::LoadBalancer",
        }
    }

    fn model_service(self) -> &'static str {
        match self {
            Self::Ec2Instance | Self::Ec2Volume | Self::Vpc => "ec2",
            Self::RdsInstance => "rds",
            Self::LambdaFunction => "lambda",
            Self::S3Bucket => "s3",
            Self::LoadBalancer => "elastic-load-balancing-v2",
        }
    }

    fn mapping(self) -> &'static [MappingField] {
        mapping::mapping(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    Text,
    Integer,
    Boolean,
    Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MappingField {
    pub view_name: &'static str,
    pub source_path: &'static [SourceField],
    pub field_type: FieldType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceField {
    pub name: &'static str,
    pub id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValue<'a> {
    Text(Option<&'a str>),
    Integer(Option<i64>),
    Boolean(Option<bool>),
    Timestamp(Option<(i64, u32)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectedField<'a> {
    pub name: &'static str,
    pub value: FieldValue<'a>,
    pub state: FieldState,
}

impl ProjectedField<'_> {
    pub fn as_text(&self) -> Option<&str> {
        match self.value {
            FieldValue::Text(value) => value,
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self.value {
            FieldValue::Integer(value) => value,
            _ => None,
        }
    }

    pub fn as_boolean(&self) -> Option<bool> {
        match self.value {
            FieldValue::Boolean(value) => value,
            _ => None,
        }
    }

    pub fn as_timestamp(&self) -> Option<(i64, u32)> {
        match self.value {
            FieldValue::Timestamp(value) => value,
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourcePathSegment {
    Field(u32),
    Name(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownSourceField {
    pub path: Vec<SourcePathSegment>,
    pub catalog_known: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceProvenance<'a> {
    Source(Provenance<'a>),
    UnmappedSourceField {
        path: Vec<SourcePathSegment>,
        catalog_known: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRow<'a> {
    pub identity: q01::ResourceIdentity<'a>,
    pub scope: Scope<'a>,
    pub as_of_ms: i64,
    pub confidence: Confidence,
    pub mapping_version: u16,
    pub status: ProjectionStatus,
    pub fields: Vec<ProjectedField<'a>>,
    pub provenance: Vec<ServiceProvenance<'a>>,
}
#[derive(Clone, Copy)]
pub struct ServiceViewRequest<'a> {
    pub kind: ServiceKind,
    pub identity: q01::ResourceIdentity<'a>,
    pub scope: Scope<'a>,
    pub as_of_ms: i64,
    pub confidence: Confidence,
    pub provenance: &'a [Provenance<'a>],
    pub record: &'a [u8],
    pub mapping_version: u16,
}

impl ServiceRow<'_> {
    pub fn field(&self, name: &str) -> Option<&ProjectedField<'_>> {
        self.fields.iter().find(|field| field.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryRequest<'a> {
    pub scope: Scope<'a>,
    pub kind: ServiceKind,
    pub mapping_version: u16,
    pub limit: usize,
    pub after: Option<ServiceCursor<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceCursor<'a> {
    identity: q01::ResourceIdentity<'a>,
    scope: Scope<'a>,
    kind: ServiceKind,
    mapping_version: u16,
    as_of_ms: i64,
    snapshot_fingerprint: [u8; 32],
}

impl ServiceCursor<'_> {
    pub fn identity(&self) -> q01::ResourceIdentity<'_> {
        self.identity
    }

    pub fn scope(&self) -> Scope<'_> {
        self.scope
    }

    pub fn as_of_ms(&self) -> i64 {
        self.as_of_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownKindEvidence<'a> {
    pub identity: q01::ResourceIdentity<'a>,
    pub as_of_ms: i64,
    pub confidence: Confidence,
    pub record: &'a [u8],
    pub provenance: Vec<Provenance<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceView<'a> {
    pub scope: Scope<'a>,
    pub as_of_ms: i64,
    pub rows: Vec<ServiceRow<'a>>,
    pub unknown_kinds: Vec<UnknownKindEvidence<'a>>,
    pub next: Option<ServiceCursor<'a>>,
    pub coverage: q01::ScopeCoverageState,
    pub mapping_version: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    Cancelled,
    Query(QueryError),
    InvalidLimit,
    InvalidMappingVersion { requested: u16, supported: u16 },
    MappingUnavailable,
    KindMismatch,
    UnknownKind,
    MalformedRecord,
    DuplicateSourceField,
    SourceFieldLimit,
    UnknownFieldLimit,
    UnknownKindLimit,
    Allocation,
    MissingIdentity,
}

impl From<inventory_core::catalog::CatalogError> for ProjectionError {
    fn from(_: inventory_core::catalog::CatalogError) -> Self {
        Self::MappingUnavailable
    }
}

impl From<QueryError> for ProjectionError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "service view projection failed: {self:?}")
    }
}

impl Error for ProjectionError {}

pub fn query<'a>(
    snapshot: &'a Snapshot<'_>,
    catalog: &'a RuntimeCatalog<'_>,
    request: QueryRequest<'a>,
    cancel: &CancellationToken,
) -> Result<ServiceView<'a>, ProjectionError> {
    if cancel.is_cancelled() {
        return Err(ProjectionError::Cancelled);
    }
    if request.limit == 0 || request.limit > MAX_ROWS {
        return Err(ProjectionError::InvalidLimit);
    }
    validate_mapping_version(request.mapping_version)?;
    mapping::validate_kind_contract(catalog, request.kind)?;
    let mut rows = Vec::new();
    rows.try_reserve_exact(request.limit)
        .map_err(|_| ProjectionError::Allocation)?;
    let fingerprint = snapshot_fingerprint(snapshot);
    if request.after.is_some_and(|cursor| {
        cursor.scope != request.scope
            || cursor.kind != request.kind
            || cursor.mapping_version != request.mapping_version
            || cursor.as_of_ms != snapshot.finished_at_ms()
            || cursor.snapshot_fingerprint != fingerprint
    }) {
        return Err(ProjectionError::Query(QueryError::InvalidCursor));
    }
    let mut after = None;
    let (unknown_kinds, scan_coverage, mut coverage, mut as_of_ms) =
        scan_unknown_kind_evidence(snapshot, catalog, request.scope, cancel)?;
    let mut emitted_identity = None;
    let mut has_more = false;
    let mut page_count = 0usize;
    let max_pages = MAX_PAGES;
    while page_count < max_pages {
        if cancel.is_cancelled() {
            return Err(ProjectionError::Cancelled);
        }
        let relation = q01::query(
            snapshot,
            catalog,
            request.scope,
            after,
            q01::MAX_PAGE_SIZE,
            cancel,
        )
        .map_err(map_relation_error)?;
        as_of_ms = relation.as_of_ms;
        coverage = relation.coverage();
        for resource in relation.resources() {
            let selected = matches!(resource.identity.kind,
                KindState::Known(kind) if kind == request.kind.source_kind());
            if !selected {
                continue;
            }
            validate_scope(resource.scope, resource.identity, request.kind)?;
            if request
                .after
                .is_some_and(|cursor| !identity_key_after(resource.identity, cursor.identity))
            {
                continue;
            }
            if rows.len() == request.limit {
                has_more = true;
                continue;
            }
            let provenance = relation
                .provenance_for(resource)
                .ok_or(ProjectionError::MalformedRecord)?;
            let schema = resource.schema.ok_or(ProjectionError::MappingUnavailable)?;
            let (fields, unknown_source_fields, status) = project_record(
                catalog.catalog(),
                schema,
                resource.record,
                request.kind,
                resource.identity.id,
            )?;
            let mut owned_provenance = service_provenance(provenance, unknown_source_fields)?;
            owned_provenance.shrink_to_fit();
            rows.push(ServiceRow {
                identity: resource.identity,
                scope: resource.scope,
                as_of_ms: relation.as_of_ms,
                confidence: resource.confidence,
                mapping_version: MAPPING_VERSION,
                status,
                fields,
                provenance: owned_provenance,
            });
            emitted_identity = Some(resource.identity);
        }
        after = relation.next;
        if after.is_none() {
            break;
        }
        page_count = page_count
            .checked_add(1)
            .ok_or(ProjectionError::SourceFieldLimit)?;
    }
    if cancel.is_cancelled() {
        return Err(ProjectionError::Cancelled);
    }
    let next = if has_more {
        emitted_identity.map(|identity| ServiceCursor {
            identity,
            scope: request.scope,
            kind: request.kind,
            mapping_version: request.mapping_version,
            as_of_ms,
            snapshot_fingerprint: fingerprint,
        })
    } else {
        None
    };
    let coverage = if !unknown_kinds.is_empty() || scan_coverage == q01::ScopeCoverageState::Partial
    {
        q01::ScopeCoverageState::Partial
    } else {
        coverage
    };
    Ok(ServiceView {
        scope: request.scope,
        as_of_ms,
        rows,
        unknown_kinds,
        next,
        coverage,
        mapping_version: MAPPING_VERSION,
    })
}

fn scan_unknown_kind_evidence<'a>(
    snapshot: &'a Snapshot<'_>,
    catalog: &'a RuntimeCatalog<'_>,
    scope: Scope<'a>,
    cancel: &CancellationToken,
) -> Result<
    (
        Vec<UnknownKindEvidence<'a>>,
        q01::ScopeCoverageState,
        q01::ScopeCoverageState,
        i64,
    ),
    ProjectionError,
> {
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(MAX_UNKNOWN_FIELDS)
        .map_err(|_| ProjectionError::Allocation)?;
    let mut after = None;
    let mut page_count = 0usize;
    let mut coverage = q01::ScopeCoverageState::Uncovered;
    let mut as_of_ms = snapshot.finished_at_ms();
    while page_count < MAX_PAGES {
        if cancel.is_cancelled() {
            return Err(ProjectionError::Cancelled);
        }
        let relation = q01::query(snapshot, catalog, scope, after, q01::MAX_PAGE_SIZE, cancel)
            .map_err(map_relation_error)?;
        as_of_ms = relation.as_of_ms;
        coverage = relation.coverage();
        for resource in relation.resources() {
            let KindState::Unknown(_) = resource.identity.kind else {
                continue;
            };
            if evidence.len() == MAX_UNKNOWN_FIELDS {
                return Err(ProjectionError::UnknownKindLimit);
            }
            let provenance = relation
                .provenance_for(resource)
                .ok_or(ProjectionError::MalformedRecord)?;
            let mut owned_provenance = Vec::new();
            owned_provenance
                .try_reserve_exact(provenance.len())
                .map_err(|_| ProjectionError::Allocation)?;
            owned_provenance.extend_from_slice(provenance);
            evidence.push(UnknownKindEvidence {
                identity: resource.identity,
                as_of_ms: relation.as_of_ms,
                confidence: resource.confidence,
                record: resource.record,
                provenance: owned_provenance,
            });
        }
        after = relation.next;
        if after.is_none() {
            break;
        }
        page_count = page_count
            .checked_add(1)
            .ok_or(ProjectionError::SourceFieldLimit)?;
    }
    if after.is_some() {
        coverage = q01::ScopeCoverageState::Partial;
    }
    let relation_coverage = coverage;
    let unknown_coverage = if after.is_some() {
        q01::ScopeCoverageState::Partial
    } else {
        coverage
    };
    Ok((evidence, unknown_coverage, relation_coverage, as_of_ms))
}

pub fn project_service_view<'a>(
    request: ServiceViewRequest<'a>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<ServiceRow<'a>, ProjectionError> {
    let ServiceViewRequest {
        kind,
        identity,
        scope,
        as_of_ms,
        confidence,
        provenance,
        record,
        mapping_version,
    } = request;
    validate_identity(identity)?;
    validate_scope(scope, identity, kind)?;
    validate_mapping_version(mapping_version)?;
    mapping::validate_kind_contract(catalog, kind)?;
    let identity_kind = match identity.kind {
        KindState::Known(value) => value,
        KindState::Unknown(_) => return Err(ProjectionError::UnknownKind),
    };
    if identity_kind != kind.source_kind() {
        return Err(ProjectionError::KindMismatch);
    }
    if scope.account != Some(identity.account) || scope.region != Some(identity.region) {
        return Err(ProjectionError::KindMismatch);
    }
    let schema = catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == identity_kind)
        .map(AsRef::as_ref)
        .ok_or(ProjectionError::MappingUnavailable)?;
    let (fields, unknown_source_fields, status) =
        project_record(catalog.catalog(), schema, record, kind, identity.id)?;
    let owned_provenance = service_provenance(provenance, unknown_source_fields)?;
    Ok(ServiceRow {
        identity,
        scope,
        as_of_ms,
        confidence,
        mapping_version: MAPPING_VERSION,
        status,
        fields,
        provenance: owned_provenance,
    })
}

fn service_provenance<'a>(
    source: &[Provenance<'a>],
    unknown: Vec<UnknownSourceField>,
) -> Result<Vec<ServiceProvenance<'a>>, ProjectionError> {
    let capacity = source
        .len()
        .checked_add(unknown.len())
        .ok_or(ProjectionError::Allocation)?;
    let mut provenance = Vec::new();
    provenance
        .try_reserve_exact(capacity)
        .map_err(|_| ProjectionError::Allocation)?;
    provenance.extend(source.iter().copied().map(ServiceProvenance::Source));
    provenance.extend(
        unknown
            .into_iter()
            .map(|field| ServiceProvenance::UnmappedSourceField {
                path: field.path,
                catalog_known: field.catalog_known,
            }),
    );
    Ok(provenance)
}

fn validate_mapping_version(version: u16) -> Result<(), ProjectionError> {
    if version == MAPPING_VERSION {
        return Ok(());
    }
    Err(ProjectionError::InvalidMappingVersion {
        requested: version,
        supported: MAPPING_VERSION,
    })
}

fn validate_scope(
    scope: Scope<'_>,
    identity: q01::ResourceIdentity<'_>,
    kind: ServiceKind,
) -> Result<(), ProjectionError> {
    let partition = match scope.partition {
        "aws" => Partition::Aws,
        "aws-cn" => Partition::AwsCn,
        "aws-us-gov" => Partition::AwsUsGov,
        _ => return Err(ProjectionError::MissingIdentity),
    };
    if scope.account != Some(identity.account)
        || scope.region != Some(identity.region)
        || (identity.region == "global" && kind != ServiceKind::S3Bucket)
        || (identity.region != "global" && !partition.accepts_region(identity.region))
    {
        return Err(ProjectionError::KindMismatch);
    }
    Ok(())
}

fn identity_key_after(
    identity: q01::ResourceIdentity<'_>,
    cursor: q01::ResourceIdentity<'_>,
) -> bool {
    (
        identity.account,
        identity.region,
        match identity.kind {
            KindState::Known(kind) | KindState::Unknown(kind) => kind,
        },
        identity.id,
    ) > (
        cursor.account,
        cursor.region,
        match cursor.kind {
            KindState::Known(kind) | KindState::Unknown(kind) => kind,
        },
        cursor.id,
    )
}

fn validate_identity(identity: q01::ResourceIdentity<'_>) -> Result<(), ProjectionError> {
    let kind = match identity.kind {
        KindState::Known(kind) | KindState::Unknown(kind) => kind,
    };
    if !AccountId::is_valid(identity.account)
        || !Region::is_valid(identity.region)
        || !Kind::is_valid(kind)
        || !ResourceId::is_valid(identity.id)
    {
        return Err(ProjectionError::MissingIdentity);
    }
    Ok(())
}

fn map_relation_error(error: RelationError) -> ProjectionError {
    match error {
        RelationError::Cancelled => ProjectionError::Cancelled,
        RelationError::Query(error) => ProjectionError::Query(error),
    }
}

fn project_record<'a>(
    catalog: Catalog<'_>,
    schema: &inventory_core::inventory::KindSchema,
    record: &'a [u8],
    kind: ServiceKind,
    identity_id: &'a str,
) -> Result<
    (
        Vec<ProjectedField<'a>>,
        Vec<UnknownSourceField>,
        ProjectionStatus,
    ),
    ProjectionError,
> {
    let mapping = kind.mapping();
    if mapping.is_empty() || mapping.len() > MAX_MAPPING_FIELDS {
        return Err(ProjectionError::MappingUnavailable);
    }
    validate_mapping(catalog, schema, kind, mapping)?;
    let root = MapRef::from_bytes_bounded(record).map_err(map_record_error)?;
    let field_count = root.count().map_err(map_record_error)?;
    if !decision::source_fields_within_limit(field_count, MAX_SOURCE_FIELDS) {
        return Err(ProjectionError::SourceFieldLimit);
    }
    let mut fields = Vec::new();
    fields
        .try_reserve_exact(mapping.len())
        .map_err(|_| ProjectionError::Allocation)?;
    let mut unknown_source_fields = Vec::new();
    unknown_source_fields
        .try_reserve_exact(MAX_UNKNOWN_FIELDS)
        .map_err(|_| ProjectionError::Allocation)?;
    for mapped in mapping {
        let mut value = project_path(root, mapped)?;
        if mapped.view_name == "id" {
            if value.is_some_and(|value| value != ProjectedValue::Text(identity_id)) {
                return Err(ProjectionError::KindMismatch);
            }
            value = Some(ProjectedValue::Text(identity_id));
        }
        fields.push(projected_field(mapped.view_name, mapped.field_type, value)?);
    }
    unknown_source_fields.extend(unknown_fields(root, mapping, catalog)?);
    let status = if unknown_source_fields.is_empty()
        && fields
            .iter()
            .all(|field| field.state == FieldState::Present)
    {
        ProjectionStatus::Projected
    } else {
        ProjectionStatus::Partial
    };
    Ok((fields, unknown_source_fields, status))
}

fn projected_field<'a>(
    name: &'static str,
    field_type: FieldType,
    value: Option<ProjectedValue<'a>>,
) -> Result<ProjectedField<'a>, ProjectionError> {
    let state = decision::field_decision(value.is_some());
    if !decision::presence_matches_value(state.present, value.is_some()) {
        return Err(ProjectionError::MalformedRecord);
    }
    let numeric = match value {
        Some(ProjectedValue::Integer(number)) => {
            Some(decision::numeric_decision(true, number == 0))
        }
        _ => None,
    };
    let state = if state.present {
        FieldState::Present
    } else {
        FieldState::Absent
    };
    let value = match (field_type, value) {
        (FieldType::Text, Some(ProjectedValue::Text(value))) => FieldValue::Text(Some(value)),
        (FieldType::Integer, Some(ProjectedValue::Integer(value))) => {
            FieldValue::Integer(Some(value))
        }
        (FieldType::Boolean, Some(ProjectedValue::Boolean(value))) => {
            FieldValue::Boolean(Some(value))
        }
        (FieldType::Timestamp, Some(ProjectedValue::Timestamp(seconds, nanos))) => {
            FieldValue::Timestamp(Some((seconds, nanos)))
        }
        (FieldType::Text, None) => FieldValue::Text(None),
        (FieldType::Integer, None) => FieldValue::Integer(None),
        (FieldType::Boolean, None) => FieldValue::Boolean(None),
        (FieldType::Timestamp, None) => FieldValue::Timestamp(None),
        _ => return Err(ProjectionError::MalformedRecord),
    };
    if let Some(numeric) = numeric
        && (!decision::presence_matches_value(state == FieldState::Present, numeric.value_present)
            || (numeric.is_zero && !numeric.value_present))
    {
        return Err(ProjectionError::MalformedRecord);
    }
    Ok(ProjectedField { name, value, state })
}

fn project_path<'a>(
    root: MapRef<'a>,
    field: &MappingField,
) -> Result<Option<ProjectedValue<'a>>, ProjectionError> {
    if field.source_path.is_empty() || field.source_path.len() > 4 {
        return Err(ProjectionError::MappingUnavailable);
    }
    let (last, parents) = field
        .source_path
        .split_last()
        .ok_or(ProjectionError::MappingUnavailable)?;
    let mut map = root;
    for parent in parents {
        let field_id = FieldId::new(parent.id).map_err(map_record_error)?;
        match map.get_field(field_id).map_err(map_record_error)? {
            Some(ValueRef::Map(nested)) => map = nested,
            Some(ValueRef::Null) | None => return Ok(None),
            Some(_) => return Err(ProjectionError::MalformedRecord),
        }
    }
    let field_id = FieldId::new(last.id).map_err(map_record_error)?;
    let value = match map.get_field(field_id).map_err(map_record_error)? {
        None | Some(ValueRef::Null) => None,
        Some(value) => Some(value),
    };
    let resolution = decision::source_resolution(true, value.is_some());
    if !resolution.matches_schema {
        return Err(ProjectionError::MappingUnavailable);
    }
    if !resolution.projected {
        return Ok(None);
    }
    let value = value.ok_or(ProjectionError::MalformedRecord)?;
    match (field.field_type, value) {
        (FieldType::Text, ValueRef::Text(value)) if value.len() <= MAX_PROJECTED_STRING_BYTES => {
            Ok(Some(ProjectedValue::Text(value)))
        }
        (FieldType::Integer, ValueRef::Int(value)) => Ok(Some(ProjectedValue::Integer(value))),
        (FieldType::Boolean, ValueRef::Bool(value)) => Ok(Some(ProjectedValue::Boolean(value))),
        (FieldType::Timestamp, ValueRef::Time(value)) => Ok(Some(ProjectedValue::Timestamp(
            value.seconds(),
            value.nanoseconds(),
        ))),
        _ => Err(ProjectionError::MalformedRecord),
    }
}

fn unknown_fields(
    root: MapRef<'_>,
    mapping: &[MappingField],
    catalog: Catalog<'_>,
) -> Result<Vec<UnknownSourceField>, ProjectionError> {
    let mut unknown = Vec::new();
    unknown
        .try_reserve_exact(MAX_UNKNOWN_FIELDS)
        .map_err(|_| ProjectionError::Allocation)?;
    let mut path = Vec::new();
    path.try_reserve_exact(32)
        .map_err(|_| ProjectionError::Allocation)?;
    let mut visited = 0usize;
    collect_unknown_fields(
        root,
        mapping,
        catalog,
        &mut path,
        &mut unknown,
        &mut visited,
        0,
    )?;
    Ok(unknown)
}

fn source_path_segment(
    key: KeyRef<'_>,
) -> Result<(SourcePathSegment, Option<u32>), ProjectionError> {
    match key {
        KeyRef::Field(id) => Ok((SourcePathSegment::Field(id.value()), Some(id.value()))),
        KeyRef::Name(name) => {
            let mut owned = String::new();
            owned
                .try_reserve_exact(name.len())
                .map_err(|_| ProjectionError::Allocation)?;
            owned.push_str(name);
            Ok((SourcePathSegment::Name(owned), None))
        }
    }
}

fn copy_source_path(path: &[SourcePathSegment]) -> Result<Vec<SourcePathSegment>, ProjectionError> {
    let mut owned = Vec::new();
    owned
        .try_reserve_exact(path.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for segment in path {
        let segment = match segment {
            SourcePathSegment::Field(id) => SourcePathSegment::Field(*id),
            SourcePathSegment::Name(name) => {
                let mut copy = String::new();
                copy.try_reserve_exact(name.len())
                    .map_err(|_| ProjectionError::Allocation)?;
                copy.push_str(name);
                SourcePathSegment::Name(copy)
            }
        };
        owned.push(segment);
    }
    Ok(owned)
}

fn collect_unknown_fields(
    map: MapRef<'_>,
    mapping: &[MappingField],
    catalog: Catalog<'_>,
    path: &mut Vec<SourcePathSegment>,
    unknown: &mut Vec<UnknownSourceField>,
    visited: &mut usize,
    depth: usize,
) -> Result<(), ProjectionError> {
    if depth > 32 {
        return Err(ProjectionError::MalformedRecord);
    }
    for entry in map.iter().map_err(map_record_error)? {
        let (key, value) = entry.map_err(map_record_error)?;
        let (segment, id) = source_path_segment(key)?;
        *visited = visited
            .checked_add(1)
            .ok_or(ProjectionError::SourceFieldLimit)?;
        if *visited > MAX_SOURCE_FIELDS {
            return Err(ProjectionError::SourceFieldLimit);
        }
        path.try_reserve(1)
            .map_err(|_| ProjectionError::Allocation)?;
        path.push(segment);
        let mapped_prefix = id.is_some() && mapping.iter().any(|field| {
            field.source_path.len() >= path.len()
                && field
                    .source_path
                    .iter()
                    .take(path.len())
                    .zip(path.iter())
                    .all(|(source, segment)| matches!(segment, SourcePathSegment::Field(id) if source.id == *id))
        });
        if mapped_prefix {
            if let ValueRef::Map(nested) = value {
                let next_depth = depth
                    .checked_add(1)
                    .ok_or(ProjectionError::SourceFieldLimit)?;
                collect_unknown_fields(
                    nested, mapping, catalog, path, unknown, visited, next_depth,
                )?;
            }
        } else {
            let source_matches_schema = id.is_some_and(|id| {
                mapping
                    .iter()
                    .any(|field| field.source_path.iter().any(|source| source.id == id))
            });
            if !decision::source_is_additive(source_matches_schema) {
                return Err(ProjectionError::KindMismatch);
            }
            if unknown.len() == MAX_UNKNOWN_FIELDS {
                return Err(ProjectionError::UnknownFieldLimit);
            }
            let owned_path = copy_source_path(path)?;
            unknown
                .try_reserve(1)
                .map_err(|_| ProjectionError::Allocation)?;
            let catalog_known = decision::unmapped_source_decision(id.is_some_and(|id| {
                FieldId::new(id).is_ok_and(|field| catalog.field_name(field).is_ok())
            }));
            unknown.push(UnknownSourceField {
                path: owned_path,
                catalog_known: catalog_known.catalog_known,
            });
        }
        path.pop();
    }
    Ok(())
}

fn validate_mapping(
    catalog: Catalog<'_>,
    schema: &inventory_core::inventory::KindSchema,
    kind: ServiceKind,
    mapping: &[MappingField],
) -> Result<(), ProjectionError> {
    if schema.kind().as_str() != kind.source_kind() || kind.mapping() != mapping {
        return Err(ProjectionError::MappingUnavailable);
    }
    for (index, field) in mapping.iter().enumerate() {
        if field.source_path.is_empty() || field.source_path.len() > 4 {
            return Err(ProjectionError::MappingUnavailable);
        }
        for source in field.source_path {
            let id = FieldId::new(source.id).map_err(map_record_error)?;
            if catalog.field_name(id).ok() != Some(source.name) {
                return Err(ProjectionError::MappingUnavailable);
            }
        }
        if mapping.iter().take(index).any(|prior| {
            prior.view_name == field.view_name || prior.source_path == field.source_path
        }) {
            return Err(ProjectionError::MappingUnavailable);
        }
    }
    Ok(())
}

fn snapshot_fingerprint(snapshot: &Snapshot<'_>) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"inventory-page-cursor-v1\\0");
    hash.update(snapshot.identity().partition.as_str().as_bytes());
    hash.update([0]);
    hash.update(snapshot.identity().catalog_digest);
    hash.update(snapshot.finished_at_ms().to_le_bytes());
    for frame in snapshot.manifest().frames {
        hash.update([frame.kind.byte(), frame.version]);
        hash.update(frame.count.to_le_bytes());
        hash.update(frame.digest);
    }
    hash.finalize().into()
}

fn map_record_error(error: RecordError) -> ProjectionError {
    match error {
        RecordError::Allocation => ProjectionError::Allocation,
        RecordError::DuplicateKey { .. } => ProjectionError::DuplicateSourceField,
        _ => ProjectionError::MalformedRecord,
    }
}
