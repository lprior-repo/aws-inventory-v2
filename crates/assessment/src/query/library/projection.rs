use super::LibraryRunError;
use super::decision;
pub use super::decision_core::{CapturedDetail, DetailMissingReason};
use super::decision_core::{
    InventoryRow, StateProjection, project_inventory_row, project_text_state, published_row,
};
use crate::query::q03::{
    self, ColumnSchema, QueryProvenance, RelationSchema, Scalar, ScalarType, SnapshotSchema,
    SnapshotTable, SnapshotTables,
};
use inventory_core::{
    inventory::{AccountId, Kind, KindSchema, Region, ResourceKey},
    record::{FieldId, MapRef, Record, RecordError, ValueRef},
};
use inventory_read::native::NativeReadContract;
use std::sync::Arc;

pub const MAX_CAPTURED_SCOPES: usize = q03::MAX_INPUT_ROWS;
pub const MAX_CAPTURED_RESOURCES: usize = q03::MAX_INPUT_ROWS;
pub const MAX_CAPTURED_BYTES: usize = q03::MAX_WORK_BYTES;
const MAX_STATE_PATH_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    Instances,
    Volumes,
    Snapshots,
    Vpcs,
    Subnets,
    Addresses,
    NatGateways,
    LoadBalancers,
    Databases,
    Clusters,
    Buckets,
    Functions,
    Queues,
    Topics,
    Containers,
    LogGroups,
    Backups,
    Certificates,
    Endpoints,
    Stacks,
}

impl Subject {
    pub const ALL: [Self; 20] = [
        Self::Instances,
        Self::Volumes,
        Self::Snapshots,
        Self::Vpcs,
        Self::Subnets,
        Self::Addresses,
        Self::NatGateways,
        Self::LoadBalancers,
        Self::Databases,
        Self::Clusters,
        Self::Buckets,
        Self::Functions,
        Self::Queues,
        Self::Topics,
        Self::Containers,
        Self::LogGroups,
        Self::Backups,
        Self::Certificates,
        Self::Endpoints,
        Self::Stacks,
    ];

    pub const fn pack_number(self) -> u8 {
        match self {
            Self::Instances => 1,
            Self::Volumes => 2,
            Self::Snapshots => 3,
            Self::Vpcs => 4,
            Self::Subnets => 5,
            Self::Addresses => 6,
            Self::NatGateways => 7,
            Self::LoadBalancers => 8,
            Self::Databases => 9,
            Self::Clusters => 10,
            Self::Buckets => 11,
            Self::Functions => 12,
            Self::Queues => 13,
            Self::Topics => 14,
            Self::Containers => 15,
            Self::LogGroups => super::decision_core::LOG_GROUP_PACK_NUMBER,
            Self::Backups => 17,
            Self::Certificates => 18,
            Self::Endpoints => 19,
            Self::Stacks => 20,
        }
    }

    pub(super) const fn query_id_base(self) -> u32 {
        match self {
            Self::Instances => 10,
            Self::Volumes => 20,
            Self::Snapshots => 30,
            Self::Vpcs => 40,
            Self::Subnets => 50,
            Self::Addresses => 60,
            Self::NatGateways => 70,
            Self::LoadBalancers => 80,
            Self::Databases => 90,
            Self::Clusters => 100,
            Self::Buckets => 110,
            Self::Functions => 120,
            Self::Queues => 130,
            Self::Topics => 140,
            Self::Containers => 150,
            Self::LogGroups => 160,
            Self::Backups => 170,
            Self::Certificates => 180,
            Self::Endpoints => 190,
            Self::Stacks => 200,
        }
    }

    pub const fn native_kind(self) -> &'static str {
        match self {
            Self::Instances => "aws::ec2::instance",
            Self::Volumes => "aws::ec2::volume",
            Self::Snapshots => "aws::ec2::snapshot",
            Self::Vpcs => "aws::ec2::vpc",
            Self::Subnets => "aws::ec2::subnet",
            Self::Addresses => "aws::ec2::eip",
            Self::NatGateways => "aws::ec2::nat_gateway",
            Self::LoadBalancers => "aws::elasticloadbalancing::load_balancer",
            Self::Databases => "aws::rds::db_instance",
            Self::Clusters => "aws::eks::cluster",
            Self::Buckets => "aws::s3::bucket",
            Self::Functions => "aws::lambda::function",
            Self::Queues => "aws::sqs::queue",
            Self::Topics => "aws::sns::topic",
            Self::Containers => "aws::ecs::cluster",
            Self::LogGroups => "aws::logs::log_group",
            Self::Backups => "aws::backup::backup_vault",
            Self::Certificates => "aws::acm::certificate",
            Self::Endpoints => "aws::ec2::vpc_endpoint",
            Self::Stacks => "aws::cloudformation::stack",
        }
    }

    pub const fn catalog_kind(self) -> &'static str {
        match self {
            Self::Instances => super::decision_core::EC2_INSTANCE_CATALOG_KIND,
            Self::Volumes => "AWS::EC2::Volume",
            Self::Snapshots => "AWS::EC2::Snapshot",
            Self::Vpcs => "AWS::EC2::VPC",
            Self::Subnets => "AWS::EC2::Subnet",
            Self::Addresses => "AWS::EC2::EIP",
            Self::NatGateways => "AWS::EC2::NatGateway",
            Self::LoadBalancers => "AWS::ElasticLoadBalancing::LoadBalancer",
            Self::Databases => "AWS::RDS::DBInstance",
            Self::Clusters => "AWS::EKS::Cluster",
            Self::Buckets => "AWS::S3::Bucket",
            Self::Functions => "AWS::Lambda::Function",
            Self::Queues => "AWS::SQS::Queue",
            Self::Topics => "AWS::SNS::Topic",
            Self::Containers => "AWS::ECS::Cluster",
            Self::LogGroups => super::decision_core::LOG_GROUP_CATALOG_KIND,
            Self::Backups => "AWS::Backup::BackupVault",
            Self::Certificates => "AWS::ACM::Certificate",
            Self::Endpoints => "AWS::EC2::VPCEndpoint",
            Self::Stacks => "AWS::CloudFormation::Stack",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectFieldPath {
    subject: Subject,
    path: Box<[FieldId]>,
    extractor: StateExtractor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum StateExtractor {
    Text,
    StringLabel {
        path: Box<[FieldId]>,
        true_value: &'static str,
        true_label: &'static str,
        false_value: &'static str,
        false_label: &'static str,
    },
    NamedStringLabel {
        parent_map_path: Box<[FieldId]>,
        field_name: &'static str,
        true_value: &'static str,
        true_label: &'static str,
        false_value: &'static str,
        false_label: &'static str,
    },
    EipAssociation {
        association_id: Box<[FieldId]>,
        instance_id: Box<[FieldId]>,
        network_interface_id: Box<[FieldId]>,
    },
}

impl SubjectFieldPath {
    /// The path must identify a catalog-typed field in the selected subject's
    /// native schema. The capture validates its type before projection.
    pub fn new(subject: Subject, path: Vec<FieldId>) -> Self {
        Self {
            subject,
            path: path.into_boxed_slice(),
            extractor: StateExtractor::Text,
        }
    }

    pub fn queue_fifo(path: Vec<FieldId>) -> Self {
        Self::string_label(Subject::Queues, path, "true", "fifo", "false", "standard")
    }

    /// SQS: the `FifoQueue` entry of the `Attributes` string map, whose
    /// entries the sweep stores under name keys.
    pub fn queue_fifo_attribute(parent_map_path: Vec<FieldId>) -> Self {
        Self {
            subject: Subject::Queues,
            path: Box::new([]),
            extractor: StateExtractor::NamedStringLabel {
                parent_map_path: parent_map_path.into_boxed_slice(),
                field_name: "FifoQueue",
                true_value: "true",
                true_label: "fifo",
                false_value: "false",
                false_label: "standard",
            },
        }
    }

    pub fn topic_fifo_attribute(parent_map_path: Vec<FieldId>) -> Self {
        Self {
            subject: Subject::Topics,
            path: Box::new([]),
            extractor: StateExtractor::NamedStringLabel {
                parent_map_path: parent_map_path.into_boxed_slice(),
                field_name: "FifoTopic",
                true_value: "true",
                true_label: "fifo",
                false_value: "false",
                false_label: "standard",
            },
        }
    }

    fn string_label(
        subject: Subject,
        path: Vec<FieldId>,
        true_value: &'static str,
        true_label: &'static str,
        false_value: &'static str,
        false_label: &'static str,
    ) -> Self {
        Self {
            subject,
            path: Box::new([]),
            extractor: StateExtractor::StringLabel {
                path: path.into_boxed_slice(),
                true_value,
                true_label,
                false_value,
                false_label,
            },
        }
    }

    pub fn eip_association(
        association_id: Vec<FieldId>,
        instance_id: Vec<FieldId>,
        network_interface_id: Vec<FieldId>,
    ) -> Self {
        Self {
            subject: Subject::Addresses,
            path: Box::new([]),
            extractor: StateExtractor::EipAssociation {
                association_id: association_id.into_boxed_slice(),
                instance_id: instance_id.into_boxed_slice(),
                network_interface_id: network_interface_id.into_boxed_slice(),
            },
        }
    }

    pub const fn subject(&self) -> Subject {
        self.subject
    }
    pub fn path(&self) -> &[FieldId] {
        &self.path
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageFailure {
    MissingScope,
    Partial,
    Failed,
    Truncated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedCoverage {
    Complete,
    Unknown(CoverageFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedScope {
    account: AccountId,
    region: Region,
    kind: Kind,
    coverage: CapturedCoverage,
}

impl CapturedScope {
    pub fn new(account: AccountId, region: Region, kind: Kind, coverage: CapturedCoverage) -> Self {
        Self {
            account,
            region,
            kind,
            coverage,
        }
    }

    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn kind(&self) -> &Kind {
        &self.kind
    }
    pub const fn coverage(&self) -> CapturedCoverage {
        self.coverage
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedResource {
    key: ResourceKey,
    record: Record,
    detail: CapturedDetail,
}

impl CapturedResource {
    pub fn new(key: ResourceKey, record: Record, detail: CapturedDetail) -> Self {
        Self {
            key,
            record,
            detail,
        }
    }

    pub fn key(&self) -> &ResourceKey {
        &self.key
    }
    pub fn record(&self) -> &Record {
        &self.record
    }
    pub const fn detail(&self) -> CapturedDetail {
        self.detail
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedInventory {
    contract: NativeReadContract,
    schemas: Vec<Arc<KindSchema>>,
    subject_fields: Vec<SubjectFieldPath>,
    scopes: Vec<CapturedScope>,
    resources: Vec<CapturedResource>,
}

impl CapturedInventory {
    pub fn new(
        contract: NativeReadContract,
        schemas: Vec<Arc<KindSchema>>,
        subject_fields: Vec<SubjectFieldPath>,
        scopes: Vec<CapturedScope>,
        resources: Vec<CapturedResource>,
    ) -> Result<Self, ProjectionError> {
        validate_capture_bounds(&schemas, &subject_fields, &scopes, &resources)?;
        validate_capture_bytes(&schemas, &subject_fields, &scopes, &resources)?;
        validate_contract(&contract)?;
        validate_schemas(&schemas)?;
        validate_subject_fields(&schemas, &subject_fields)?;
        let scopes = canonical_scopes(scopes)?;
        validate_resources(&schemas, &scopes, &resources)?;
        Ok(Self {
            contract,
            schemas,
            subject_fields,
            scopes,
            resources,
        })
    }

    pub fn contract(&self) -> &NativeReadContract {
        &self.contract
    }
    pub fn schemas(&self) -> &[Arc<KindSchema>] {
        &self.schemas
    }
    pub fn subject_fields(&self) -> &[SubjectFieldPath] {
        &self.subject_fields
    }
    pub fn scopes(&self) -> &[CapturedScope] {
        &self.scopes
    }
    pub fn resources(&self) -> &[CapturedResource] {
        &self.resources
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeStatus {
    Complete,
    Unknown(CoverageFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeCoverage {
    account: AccountId,
    region: Region,
    kind: Kind,
    status: ScopeStatus,
}

impl ScopeCoverage {
    pub fn new(account: AccountId, region: Region, kind: Kind, status: ScopeStatus) -> Self {
        Self {
            account,
            region,
            kind,
            status,
        }
    }

    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn kind(&self) -> &Kind {
        &self.kind
    }
    pub const fn status(&self) -> ScopeStatus {
        self.status
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageReport {
    scopes: Vec<ScopeCoverage>,
}

impl CoverageReport {
    pub fn from_scopes(scopes: Vec<ScopeCoverage>) -> Result<Self, ProjectionError> {
        if scopes.len() > MAX_CAPTURED_SCOPES {
            return Err(ProjectionError::Limit);
        }
        let scopes = canonical_coverage_scopes(scopes)?;
        Ok(Self { scopes })
    }

    pub fn scopes(&self) -> &[ScopeCoverage] {
        &self.scopes
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::reflect)]
    pub fn is_complete_for(
        &self,
        subject: Subject,
        account: Option<&str>,
        region: Option<&str>,
    ) -> bool {
        decision::coverage_complete_by_scopes(self, subject, account, region)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pair: BoundProjection,
}

impl Projection {
    pub const fn tables(&self) -> &SnapshotTables {
        &self.pair.tables
    }
    pub const fn coverage(&self) -> &CoverageReport {
        &self.pair.coverage
    }
    pub fn into_parts(self) -> BoundProjection {
        self.pair
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundProjection {
    tables: SnapshotTables,
    coverage: CoverageReport,
}

impl BoundProjection {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(admitted => ensures
        admitted == decision::coverage_complete(self.coverage, subject, account, region),
    ))]
    #[cfg_attr(flux, flux::sig(fn(&BoundProjection, Subject, Option<&str>, Option<&str>) -> Result<bool, LibraryRunError>[decision::coverage_complete(self.coverage, subject, account, region)]))]
    pub fn admitted(
        &self,
        subject: Subject,
        account: Option<&str>,
        region: Option<&str>,
    ) -> Result<bool, LibraryRunError> {
        match super::decision_core::coverage_admission(decision::coverage_complete(
            &self.coverage,
            subject,
            account,
            region,
        )) {
            Ok(()) => Ok(true),
            Err(super::decision_core::CoverageAdmissionError::CoverageIncomplete) => {
                Err(LibraryRunError::CoverageIncomplete)
            }
        }
    }

    pub const fn tables(&self) -> &SnapshotTables {
        &self.tables
    }

    pub const fn coverage(&self) -> &CoverageReport {
        &self.coverage
    }
}

pub struct CapturedProjection;

impl CapturedProjection {
    pub fn project(
        capture: &CapturedInventory,
        subject: Subject,
    ) -> Result<Projection, ProjectionError> {
        let state_field = subject_path(capture, subject)?;
        reject_unsupported_details(capture, subject)?;
        let coverage = coverage_report(capture, subject)?;
        let resources = canonical_resources(capture, subject)?;
        let rows = project_rows(capture, subject, state_field, &coverage, &resources)?;
        let schema = inventory_schema()?;
        let table = SnapshotTable::new("inventory_resources", rows);
        let provenance = provenance(capture, subject, &coverage, &resources);
        let tables = SnapshotTables::new(schema, vec![table], provenance)?;
        Ok(Projection {
            pair: BoundProjection { tables, coverage },
        })
    }
}

fn reject_unsupported_details(
    capture: &CapturedInventory,
    subject: Subject,
) -> Result<(), ProjectionError> {
    let unsupported = capture.resources.iter().any(|resource| {
        decision::subject_kind_matches(subject, &resource.key.kind)
            && matches!(resource.detail, CapturedDetail::Unsupported)
    });
    if unsupported {
        Err(ProjectionError::UnsupportedDetail)
    } else {
        Ok(())
    }
}

fn canonical_resources(
    capture: &CapturedInventory,
    subject: Subject,
) -> Result<Vec<&CapturedResource>, ProjectionError> {
    let mut ordered = Vec::new();
    ordered
        .try_reserve(capture.resources.len())
        .map_err(|_| ProjectionError::Allocation)?;
    ordered.extend(
        capture
            .resources
            .iter()
            .filter(|resource| decision::subject_kind_matches(subject, &resource.key.kind)),
    );
    ordered.sort_unstable_by(|left, right| left.key.cmp(&right.key));
    let mut unique: Vec<&CapturedResource> = Vec::new();
    unique
        .try_reserve(ordered.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for resource in ordered {
        let prior = unique.last().copied();
        let same_identity = prior.is_some_and(|value| value.key == resource.key);
        let same_payload = prior.is_some_and(|value| {
            value.record == resource.record && value.detail == resource.detail
        });
        match decision::classify_identity_repeat(same_identity, same_payload) {
            decision::IdentityRepeat::New => unique.push(resource),
            decision::IdentityRepeat::Duplicate => {}
            decision::IdentityRepeat::Conflict => {
                return Err(ProjectionError::ConflictingIdentity);
            }
        }
    }
    Ok(unique)
}

/// `CoverageReport::is_complete_for` for one subject, folded once over the
/// coverage scopes into an `(account, region)` index so each lookup is O(1)
/// instead of a linear scan per distinct scope.
struct ScopeCompleteness<'a> {
    by_scope: std::collections::HashMap<(&'a str, &'a str), (bool, bool)>,
}

impl<'a> ScopeCompleteness<'a> {
    fn index(coverage: &'a CoverageReport, subject: Subject) -> Result<Self, ProjectionError> {
        let mut by_scope = std::collections::HashMap::new();
        by_scope
            .try_reserve(coverage.scopes().len())
            .map_err(|_| ProjectionError::Allocation)?;
        for scope in coverage.scopes() {
            if !decision::subject_kind_matches(subject, scope.kind()) {
                continue;
            }
            let entry = by_scope
                .entry((scope.account().as_str(), scope.region().as_str()))
                .or_insert((false, true));
            *entry = (true, entry.1 && scope.status() == ScopeStatus::Complete);
        }
        Ok(Self { by_scope })
    }

    fn is_complete_for(&self, account: &str, region: &str) -> bool {
        let (has_matching_scope, all_matching_complete) = self
            .by_scope
            .get(&(account, region))
            .copied()
            .unwrap_or((false, true));
        decision::coverage_scope_result(has_matching_scope, all_matching_complete)
    }
}

fn project_rows(
    capture: &CapturedInventory,
    subject: Subject,
    state_field: &SubjectFieldPath,
    coverage: &CoverageReport,
    resources: &[&CapturedResource],
) -> Result<Vec<Vec<Scalar>>, ProjectionError> {
    let mut rows = Vec::new();
    rows.try_reserve(resources.len())
        .map_err(|_| ProjectionError::Allocation)?;
    let contract_valid = validate_contract(&capture.contract).map(|()| true)?;
    let identity_consistent = true;
    let completeness = ScopeCompleteness::index(coverage, subject)?;
    for resource in resources.iter().copied() {
        let key = &resource.key;
        let subject_match = decision::subject_kind_matches(subject, &key.kind);
        decision::require_scope_index(find_scope_index(&capture.scopes, key))?;
        let scope_complete =
            completeness.is_complete_for(key.account.as_str(), key.region.as_str());
        let detail_supported = matches!(
            resource.detail,
            CapturedDetail::Complete | CapturedDetail::Missing(_)
        );
        let safe = decision::projection_is_safe(
            subject_match,
            contract_valid,
            scope_complete,
            identity_consistent,
            detail_supported,
        );
        let row = if safe {
            Some(project_row(resource, state_field)?)
        } else {
            None
        };
        if let Some(row) = published_row(safe, row) {
            rows.push(scalar_row(row)?);
        }
    }
    Ok(rows)
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("captured inventory exceeds bounded scope, resource, schema, or field limits")]
    Limit,
    #[error("native capture contract is incomplete or inconsistent")]
    InvalidContract,
    #[error("native kind schema is duplicated")]
    DuplicateSchema,
    #[error("subject state field path is duplicated or invalid")]
    InvalidSubjectField,
    #[error("subject has no compatible native state field schema")]
    UnsupportedSchema,
    #[error("captured scope identity is duplicated with conflicting coverage")]
    ConflictingScope,
    #[error("captured resource has no matching account, region, and kind scope")]
    MissingScope,
    #[error("captured resource has conflicting repeats of one exact identity")]
    ConflictingIdentity,
    #[error("captured native record field has the wrong type")]
    RecordFieldType,
    #[error("captured native record is malformed")]
    MalformedRecord,
    #[error("captured native detail evidence is unsupported")]
    UnsupportedDetail,
    #[error("bounded projection allocation failed")]
    Allocation,
    #[error("Q03 snapshot table rejected projected data: {0}")]
    Snapshot(#[from] q03::SnapshotError),
    #[error("Q03 snapshot schema rejected projected data: {0}")]
    Schema(#[from] q03::SchemaError),
    #[error("captured record field identifier is malformed")]
    Record(#[from] RecordError),
}

impl From<decision::ScopeLookupError> for ProjectionError {
    fn from(error: decision::ScopeLookupError) -> Self {
        match error {
            decision::ScopeLookupError::MissingScope => Self::MissingScope,
        }
    }
}

fn validate_capture_bounds(
    schemas: &[Arc<KindSchema>],
    subject_fields: &[SubjectFieldPath],
    scopes: &[CapturedScope],
    resources: &[CapturedResource],
) -> Result<(), ProjectionError> {
    if schemas.len() > Subject::ALL.len()
        || subject_fields.len() > Subject::ALL.len()
        || scopes.len() > MAX_CAPTURED_SCOPES
        || resources.len() > MAX_CAPTURED_RESOURCES
    {
        return Err(ProjectionError::Limit);
    }
    Ok(())
}

fn validate_capture_bytes(
    schemas: &[Arc<KindSchema>],
    subject_fields: &[SubjectFieldPath],
    scopes: &[CapturedScope],
    resources: &[CapturedResource],
) -> Result<(), ProjectionError> {
    let schema_bytes = schemas.iter().try_fold(0usize, |total, schema| {
        let columns = schema.columns().iter().try_fold(0usize, |bytes, column| {
            let path_bytes = column
                .path()
                .len()
                .checked_mul(std::mem::size_of::<FieldId>())
                .ok_or(ProjectionError::Limit)?;
            bytes
                .checked_add(column.name().len())
                .and_then(|bytes| bytes.checked_add(path_bytes))
                .ok_or(ProjectionError::Limit)
        })?;
        total
            .checked_add(schema.kind().as_str().len())
            .and_then(|total| total.checked_add(columns))
            .ok_or(ProjectionError::Limit)
    })?;
    let scope_bytes = scopes.iter().try_fold(0usize, |total, scope| {
        total
            .checked_add(scope.account.as_str().len())
            .and_then(|bytes| bytes.checked_add(scope.region.as_str().len()))
            .and_then(|bytes| bytes.checked_add(scope.kind.as_str().len()))
            .ok_or(ProjectionError::Limit)
    })?;
    let field_bytes = subject_fields.iter().try_fold(0usize, |total, field| {
        total
            .checked_add(extractor_path_bytes(field)?)
            .ok_or(ProjectionError::Limit)
    })?;
    let bytes = resources.iter().try_fold(schema_bytes, |total, resource| {
        let record_bytes = resource.record.as_bytes().len();
        if record_bytes > inventory_core::record::MAX_RECORD_BYTES {
            return Err(ProjectionError::Limit);
        }
        total
            .checked_add(resource.key.account.as_str().len())
            .and_then(|value| value.checked_add(resource.key.region.as_str().len()))
            .and_then(|value| value.checked_add(resource.key.kind.as_str().len()))
            .and_then(|value| value.checked_add(resource.key.id.as_str().len()))
            .and_then(|value| value.checked_add(resource.record.as_bytes().len()))
            .filter(|value| *value <= MAX_CAPTURED_BYTES)
            .ok_or(ProjectionError::Limit)
    })?;
    bytes
        .checked_add(scope_bytes)
        .and_then(|value| value.checked_add(field_bytes))
        .filter(|value| *value <= MAX_CAPTURED_BYTES)
        .map(|_| ())
        .ok_or(ProjectionError::Limit)
}

fn validate_contract(contract: &NativeReadContract) -> Result<(), ProjectionError> {
    let version_consistent = contract.collation_version == contract.actual_collation_version;
    let strings_bounded = contract.endpoint_host.len() <= 255
        && contract.database_name.len() <= 128
        && contract.collation.len() <= 256
        && contract.collation_provider.len() <= 64
        && contract
            .locale
            .as_ref()
            .is_none_or(|value| value.len() <= 256)
        && contract
            .collation_version
            .as_ref()
            .is_none_or(|value| value.len() <= 256)
        && contract
            .actual_collation_version
            .as_ref()
            .is_none_or(|value| value.len() <= 256);
    if !strings_bounded
        || contract.endpoint_host.is_empty()
        || contract.endpoint_port == 0
        || contract.catalog_digest.iter().all(|byte| *byte == 0)
        || contract.database_name.is_empty()
        || contract.database_oid == 0
        || contract.collation.is_empty()
        || contract.collation_provider.is_empty()
        || !version_consistent
    {
        return Err(ProjectionError::InvalidContract);
    }
    Ok(())
}

fn validate_schemas(schemas: &[Arc<KindSchema>]) -> Result<(), ProjectionError> {
    for (index, schema) in schemas.iter().enumerate() {
        if schemas
            .iter()
            .skip(index.saturating_add(1))
            .any(|other| other.kind() == schema.kind())
        {
            return Err(ProjectionError::DuplicateSchema);
        }
    }
    Ok(())
}

fn validate_subject_fields(
    schemas: &[Arc<KindSchema>],
    fields: &[SubjectFieldPath],
) -> Result<(), ProjectionError> {
    for (index, field) in fields.iter().enumerate() {
        if fields
            .iter()
            .skip(index.saturating_add(1))
            .any(|other| other.subject == field.subject)
        {
            return Err(ProjectionError::InvalidSubjectField);
        }
        let schema = schemas
            .iter()
            .find(|schema| schema.kind().as_str() == field.subject.catalog_kind())
            .ok_or(ProjectionError::UnsupportedSchema)?;
        match &field.extractor {
            StateExtractor::Text => validate_field_path(
                schema,
                &field.path,
                inventory_core::inventory::ScalarType::Text,
            )?,
            StateExtractor::StringLabel { path, .. } => {
                validate_field_path(schema, path, inventory_core::inventory::ScalarType::Text)?
            }
            StateExtractor::NamedStringLabel {
                parent_map_path,
                field_name,
                ..
            } => {
                if !matches!(
                    (field.subject, *field_name),
                    (Subject::Topics, "FifoTopic") | (Subject::Queues, "FifoQueue")
                ) || parent_map_path.as_ref() != [FieldId::new(2_003)?]
                {
                    return Err(ProjectionError::InvalidSubjectField);
                }
                validate_field_path(
                    schema,
                    parent_map_path,
                    inventory_core::inventory::ScalarType::Blob,
                )?;
            }
            StateExtractor::EipAssociation {
                association_id,
                instance_id,
                network_interface_id,
            } => {
                if field.subject != Subject::Addresses {
                    return Err(ProjectionError::InvalidSubjectField);
                }
                validate_field_path(
                    schema,
                    association_id,
                    inventory_core::inventory::ScalarType::Text,
                )?;
                validate_field_path(
                    schema,
                    instance_id,
                    inventory_core::inventory::ScalarType::Text,
                )?;
                validate_field_path(
                    schema,
                    network_interface_id,
                    inventory_core::inventory::ScalarType::Text,
                )?;
            }
        }
    }
    Ok(())
}

fn extractor_path_bytes(field: &SubjectFieldPath) -> Result<usize, ProjectionError> {
    let mut total = 0usize;
    let mut add = |path: &[FieldId]| -> Result<(), ProjectionError> {
        let bytes = path
            .len()
            .checked_mul(std::mem::size_of::<FieldId>())
            .ok_or(ProjectionError::Limit)?;
        total = total.checked_add(bytes).ok_or(ProjectionError::Limit)?;
        Ok(())
    };
    match &field.extractor {
        StateExtractor::Text => add(&field.path)?,
        StateExtractor::StringLabel { path, .. } => add(path)?,
        StateExtractor::EipAssociation {
            association_id,
            instance_id,
            network_interface_id,
        } => {
            add(association_id)?;
            add(instance_id)?;
            add(network_interface_id)?;
        }
        StateExtractor::NamedStringLabel {
            parent_map_path, ..
        } => add(parent_map_path)?,
    }
    Ok(total)
}

fn validate_field_path(
    schema: &KindSchema,
    path: &[FieldId],
    scalar: inventory_core::inventory::ScalarType,
) -> Result<(), ProjectionError> {
    if path.is_empty() || path.len() > MAX_STATE_PATH_DEPTH {
        return Err(ProjectionError::InvalidSubjectField);
    }
    if !schema
        .columns()
        .iter()
        .any(|column| column.path() == path && column.scalar() == scalar)
    {
        return Err(ProjectionError::UnsupportedSchema);
    }
    Ok(())
}

fn canonical_scopes(mut scopes: Vec<CapturedScope>) -> Result<Vec<CapturedScope>, ProjectionError> {
    scopes.sort_unstable_by(|left, right| {
        (&left.account, &left.region, &left.kind).cmp(&(&right.account, &right.region, &right.kind))
    });
    let mut unique: Vec<CapturedScope> = Vec::new();
    unique
        .try_reserve(scopes.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for scope in scopes {
        if let Some(prior) = unique.last()
            && prior.account == scope.account
            && prior.region == scope.region
            && prior.kind == scope.kind
        {
            if prior.coverage != scope.coverage {
                return Err(ProjectionError::ConflictingScope);
            }
            continue;
        }
        unique.push(scope);
    }
    Ok(unique)
}

fn canonical_coverage_scopes(
    mut scopes: Vec<ScopeCoverage>,
) -> Result<Vec<ScopeCoverage>, ProjectionError> {
    scopes.sort_unstable_by(|left, right| {
        (&left.account, &left.region, &left.kind).cmp(&(&right.account, &right.region, &right.kind))
    });
    let mut unique: Vec<ScopeCoverage> = Vec::new();
    unique
        .try_reserve(scopes.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for scope in scopes {
        if let Some(prior) = unique.last()
            && prior.account == scope.account
            && prior.region == scope.region
            && prior.kind == scope.kind
        {
            if prior.status != scope.status {
                return Err(ProjectionError::ConflictingScope);
            }
            continue;
        }
        unique.push(scope);
    }
    Ok(unique)
}

fn validate_resources(
    schemas: &[Arc<KindSchema>],
    scopes: &[CapturedScope],
    resources: &[CapturedResource],
) -> Result<(), ProjectionError> {
    for resource in resources {
        decision::require_scope_index(find_scope_index(scopes, &resource.key))?;
        if !schemas
            .iter()
            .any(|schema| schema.kind() == &resource.key.kind)
        {
            return Err(ProjectionError::UnsupportedSchema);
        }
    }
    Ok(())
}

fn subject_path(
    capture: &CapturedInventory,
    subject: Subject,
) -> Result<&SubjectFieldPath, ProjectionError> {
    let field = capture
        .subject_fields
        .iter()
        .find(|field| field.subject == subject)
        .ok_or(ProjectionError::UnsupportedSchema)?;
    Ok(field)
}

fn coverage_report(
    capture: &CapturedInventory,
    subject: Subject,
) -> Result<CoverageReport, ProjectionError> {
    let mut scopes = Vec::new();
    scopes
        .try_reserve(capture.scopes.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for scope in &capture.scopes {
        if !decision::subject_kind_matches(subject, &scope.kind) {
            continue;
        }
        scopes.push(ScopeCoverage {
            account: scope.account.clone(),
            region: scope.region.clone(),
            kind: scope.kind.clone(),
            status: match scope.coverage {
                CapturedCoverage::Complete => ScopeStatus::Complete,
                CapturedCoverage::Unknown(reason) => ScopeStatus::Unknown(reason),
            },
        });
    }
    CoverageReport::from_scopes(scopes)
}

fn find_scope_index(scopes: &[CapturedScope], key: &ResourceKey) -> Option<usize> {
    scopes
        .binary_search_by(|scope| {
            (&scope.account, &scope.region, &scope.kind).cmp(&(
                &key.account,
                &key.region,
                &key.kind,
            ))
        })
        .ok()
}

fn project_row<'a>(
    resource: &'a CapturedResource,
    state_field: &SubjectFieldPath,
) -> Result<InventoryRow<'a>, ProjectionError> {
    let key = &resource.key;
    let state = read_state(resource.record.root(), state_field, resource.detail)?;
    Ok(project_inventory_row(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
        state,
        resource.detail,
    ))
}

fn scalar_row(projected: InventoryRow<'_>) -> Result<Vec<Scalar>, ProjectionError> {
    let mut row = Vec::new();
    row.try_reserve(8)
        .map_err(|_| ProjectionError::Allocation)?;
    row.push(Scalar::Text(projected.account_id.into()));
    row.push(Scalar::Text(projected.region.into()));
    row.push(Scalar::Text(projected.kind.into()));
    row.push(Scalar::Text(projected.resource_id.into()));
    row.push(match projected.state {
        Some(value) => Scalar::Text(value.into()),
        None => Scalar::Null,
    });
    row.push(Scalar::Boolean(projected.state_observed));
    row.push(Scalar::Boolean(projected.details_complete));
    row.push(match projected.detail_missing_reason {
        Some(reason) => Scalar::Text(reason.into()),
        None => Scalar::Null,
    });
    Ok(row)
}

fn read_state<'a>(
    root: MapRef<'a>,
    field: &SubjectFieldPath,
    detail: CapturedDetail,
) -> Result<StateProjection<'a>, ProjectionError> {
    let complete = matches!(detail, CapturedDetail::Complete);
    let (result, observed): (Option<&'a str>, bool) = match &field.extractor {
        StateExtractor::Text => {
            let value = read_text_path(root, &field.path)?;
            let absent_groupable = !matches!(
                field.subject,
                Subject::Backups
                    | Subject::Certificates
                    | Subject::Endpoints
                    | Subject::LogGroups
                    | Subject::Clusters
            );
            let projected = project_text_state(value, complete, absent_groupable);
            (projected.value, projected.observed)
        }
        StateExtractor::StringLabel {
            path,
            true_value,
            true_label,
            false_value,
            false_label,
        } => {
            let value = read_text_path(root, path)?;
            let mapped = match value {
                Some(text) if text.eq_ignore_ascii_case(true_value) => Some(*true_label),
                Some(text) if text.eq_ignore_ascii_case(false_value) => Some(*false_label),
                Some(_) | None => None,
            };
            // Queue FIFO classification is the only StringLabel subject: a
            // captured queue with complete detail but absent or unrecognized
            // `true`/`false` attribute text has unavailable classification
            // evidence, which the documented queue semantics exclude from
            // by_state instead of reporting an observed NULL group.
            let observed = mapped.as_ref().is_some();
            (mapped, observed)
        }
        StateExtractor::NamedStringLabel {
            parent_map_path,
            field_name,
            true_value,
            true_label,
            false_value,
            false_label,
        } => {
            let value = read_named_text_path(root, parent_map_path, field_name)?;
            let mapped = map_string_label(value, true_value, true_label, false_value, false_label);
            // A topic without `FifoTopic` and with complete detail is an
            // observed absent value; a queue always needs the attribute (as
            // `queue_fifo`).
            let observed = mapped.is_some()
                || (value.is_none() && complete && field.subject == Subject::Topics);
            (mapped, observed)
        }
        StateExtractor::EipAssociation {
            association_id,
            instance_id,
            network_interface_id,
        } => {
            // Later paths are read only while earlier ones are absent, so the
            // error and read behaviour matches the prior short-circuit chain.
            let association_present = read_text_path(root, association_id)?
                .is_some_and(|value| !value.is_empty());
            let instance_present = !association_present
                && read_text_path(root, instance_id)?.is_some_and(|value| !value.is_empty());
            let interface_present = !association_present
                && !instance_present
                && read_text_path(root, network_interface_id)?
                    .is_some_and(|value| !value.is_empty());
            let associated = super::decision_core::eip_has_association_evidence(
                association_present,
                instance_present,
                interface_present,
            );
            match super::decision_core::eip_association_state(associated, complete) {
                super::decision_core::EipAssociationState::Associated => (Some("associated"), true),
                super::decision_core::EipAssociationState::Unassociated => {
                    (Some("unassociated"), true)
                }
                super::decision_core::EipAssociationState::Unknown => (None, false),
            }
        }
    };
    Ok(StateProjection {
        value: result,
        observed,
    })
}

fn map_string_label(
    value: Option<&str>,
    true_value: &str,
    true_label: &'static str,
    false_value: &str,
    false_label: &'static str,
) -> Option<&'static str> {
    value.and_then(|text| {
        if text.eq_ignore_ascii_case(true_value) {
            Some(true_label)
        } else if text.eq_ignore_ascii_case(false_value) {
            Some(false_label)
        } else {
            None
        }
    })
}

fn read_named_text_path<'a>(
    root: MapRef<'a>,
    path: &[FieldId],
    field_name: &str,
) -> Result<Option<&'a str>, ProjectionError> {
    let (last, parents) = path
        .split_last()
        .ok_or(ProjectionError::UnsupportedSchema)?;
    let mut map = root;
    for field in parents {
        match map
            .get_field(*field)
            .map_err(|_| ProjectionError::MalformedRecord)?
        {
            Some(ValueRef::Map(nested)) => map = nested,
            Some(ValueRef::Null) | None => return Ok(None),
            Some(_) => return Err(ProjectionError::RecordFieldType),
        }
    }
    let attributes = match map
        .get_field(*last)
        .map_err(|_| ProjectionError::MalformedRecord)?
    {
        Some(ValueRef::Map(attributes)) => attributes,
        Some(ValueRef::Null) | None => return Ok(None),
        Some(_) => return Err(ProjectionError::RecordFieldType),
    };
    match attributes
        .get_name(field_name)
        .map_err(|_| ProjectionError::MalformedRecord)?
    {
        Some(ValueRef::Text(value)) if value.len() <= q03::MAX_VALUE_BYTES => Ok(Some(value)),
        Some(ValueRef::Text(_)) => Err(ProjectionError::Limit),
        Some(ValueRef::Null) | None => Ok(None),
        Some(_) => Err(ProjectionError::RecordFieldType),
    }
}

fn read_text_path<'a>(
    root: MapRef<'a>,
    path: &[FieldId],
) -> Result<Option<&'a str>, ProjectionError> {
    let (last, parents) = path
        .split_last()
        .ok_or(ProjectionError::UnsupportedSchema)?;
    let mut map = root;
    for field in parents {
        match map
            .get_field(*field)
            .map_err(|_| ProjectionError::MalformedRecord)?
        {
            Some(ValueRef::Map(nested)) => map = nested,
            Some(ValueRef::Null) | None => return Ok(None),
            Some(_) => return Err(ProjectionError::RecordFieldType),
        }
    }
    match map
        .get_field(*last)
        .map_err(|_| ProjectionError::MalformedRecord)?
    {
        Some(ValueRef::Text(value)) if value.len() <= q03::MAX_VALUE_BYTES => Ok(Some(value)),
        Some(ValueRef::Text(_)) => Err(ProjectionError::Limit),
        Some(ValueRef::Null) | None => Ok(None),
        Some(_) => Err(ProjectionError::RecordFieldType),
    }
}

fn inventory_schema() -> Result<SnapshotSchema, ProjectionError> {
    SnapshotSchema::new(vec![RelationSchema::new(
        "inventory_resources",
        vec![
            ColumnSchema::new("account_id", ScalarType::Text, false),
            ColumnSchema::new("region", ScalarType::Text, false),
            ColumnSchema::new("kind", ScalarType::Text, false),
            ColumnSchema::new("resource_id", ScalarType::Text, false),
            ColumnSchema::new("state", ScalarType::Text, true),
            ColumnSchema::new("state_observed", ScalarType::Boolean, false),
            ColumnSchema::new("details_complete", ScalarType::Boolean, false),
            ColumnSchema::new("detail_missing_reason", ScalarType::Text, true),
        ],
    )])
    .map_err(ProjectionError::from)
}

fn provenance(
    capture: &CapturedInventory,
    subject: Subject,
    coverage: &CoverageReport,
    resources: &[&CapturedResource],
) -> QueryProvenance {
    let mut hash = blake3::Hasher::new_derive_key("aws-inventory captured projection v1");
    hash.update(&capture.contract.catalog_digest);
    hash.update(&capture.contract.database_oid.to_be_bytes());
    hash.update(&[subject.pack_number()]);
    if let Some(field) = capture
        .subject_fields
        .iter()
        .find(|field| field.subject == subject)
    {
        hash_extractor(&mut hash, field);
    }
    for scope in &coverage.scopes {
        hash_text(&mut hash, scope.account.as_str());
        hash_text(&mut hash, scope.region.as_str());
        hash_text(&mut hash, scope.kind.as_str());
        hash.update(&[scope_status_code(scope.status)]);
    }
    for resource in resources {
        hash_text(&mut hash, resource.key.account.as_str());
        hash_text(&mut hash, resource.key.region.as_str());
        hash_text(&mut hash, resource.key.kind.as_str());
        hash_text(&mut hash, resource.key.id.as_str());
        hash_bytes(&mut hash, resource.record.as_bytes());
        hash.update(&[detail_code(resource.detail)]);
    }
    let digest = hash.finalize();
    let revision_id = format!("capture:{}", digest.to_hex());
    QueryProvenance::new(revision_id, 0, capture.contract.catalog_digest)
}

fn hash_extractor(hash: &mut blake3::Hasher, field: &SubjectFieldPath) {
    match &field.extractor {
        StateExtractor::Text => {
            hash.update(&[0]);
            hash_path(hash, &field.path);
        }
        StateExtractor::StringLabel {
            path,
            true_value,
            true_label,
            false_value,
            false_label,
        } => {
            hash.update(&[3]);
            hash_path(hash, path);
            hash_text(hash, true_value);
            hash_text(hash, true_label);
            hash_text(hash, false_value);
            hash_text(hash, false_label);
        }
        StateExtractor::NamedStringLabel {
            parent_map_path,
            field_name,
            true_value,
            true_label,
            false_value,
            false_label,
        } => {
            hash.update(&[4]);
            hash_path(hash, parent_map_path);
            hash_text(hash, field_name);
            hash_text(hash, true_value);
            hash_text(hash, true_label);
            hash_text(hash, false_value);
            hash_text(hash, false_label);
        }
        StateExtractor::EipAssociation {
            association_id,
            instance_id,
            network_interface_id,
        } => {
            hash.update(&[2]);
            hash_path(hash, association_id);
            hash_path(hash, instance_id);
            hash_path(hash, network_interface_id);
        }
    };
}

fn hash_path(hash: &mut blake3::Hasher, path: &[FieldId]) {
    if let Ok(length) = u64::try_from(path.len()) {
        hash.update(&length.to_be_bytes());
    }
    for field in path {
        hash.update(&field.value().to_be_bytes());
    }
}

fn hash_text(hash: &mut blake3::Hasher, value: &str) {
    hash_bytes(hash, value.as_bytes());
}

fn hash_bytes(hash: &mut blake3::Hasher, value: &[u8]) {
    if let Ok(length) = u64::try_from(value.len()) {
        hash.update(&length.to_be_bytes());
        hash.update(value);
    }
}

fn scope_status_code(status: ScopeStatus) -> u8 {
    match status {
        ScopeStatus::Complete => 1,
        ScopeStatus::Unknown(CoverageFailure::MissingScope) => 2,
        ScopeStatus::Unknown(CoverageFailure::Partial) => 3,
        ScopeStatus::Unknown(CoverageFailure::Failed) => 4,
        ScopeStatus::Unknown(CoverageFailure::Truncated) => 5,
    }
}

fn detail_code(detail: CapturedDetail) -> u8 {
    match detail {
        CapturedDetail::Complete => 1,
        CapturedDetail::Missing(DetailMissingReason::NotCaptured) => 2,
        CapturedDetail::Missing(DetailMissingReason::Truncated) => 3,
        CapturedDetail::Missing(DetailMissingReason::DecodeFailed) => 4,
        CapturedDetail::Unsupported => 5,
    }
}

#[cfg(test)]
mod scope_completeness_tests {
    use super::*;

    const STACK: &str = "AWS::CloudFormation::Stack";

    fn instances_registration() -> (Arc<KindSchema>, SubjectFieldPath) {
        use crate::query::library::subject_fields::subject_registration;
        use inventory_core::catalog::runtime::RuntimeCatalog;

        let catalog =
            RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
                .expect("catalog loads");
        let registration = subject_registration(&catalog, Subject::Instances)
            .expect("instances subject registration resolves");
        (registration.schema, registration.field)
    }

    fn scope(
        account: &str,
        region: &str,
        kind: &str,
        status: ScopeStatus,
    ) -> Option<ScopeCoverage> {
        Some(ScopeCoverage::new(
            AccountId::parse(account).ok()?,
            Region::parse(region).ok()?,
            Kind::parse(kind).ok()?,
            status,
        ))
    }

    /// The precomputed index must answer exactly as the linear
    /// `CoverageReport::is_complete_for` fold for every (account, region),
    /// including absent scopes, mixed statuses and other kinds.
    #[test]
    fn index_matches_linear_fold() {
        let partial = ScopeStatus::Unknown(CoverageFailure::Partial);
        let scopes: Option<Vec<ScopeCoverage>> = [
            scope("111111111111", "us-east-1", STACK, ScopeStatus::Complete),
            scope("111111111111", "us-west-2", STACK, partial),
            scope("222222222222", "us-east-1", STACK, ScopeStatus::Complete),
            scope("222222222222", "us-west-2", "AWS::S3::Bucket", partial),
            scope(
                "333333333333",
                "us-east-1",
                "AWS::S3::Bucket",
                ScopeStatus::Complete,
            ),
        ]
        .into_iter()
        .collect();
        let report = scopes.and_then(|scopes| CoverageReport::from_scopes(scopes).ok());
        assert!(report.is_some());
        let Some(report) = report else { return };
        let index = ScopeCompleteness::index(&report, Subject::Stacks);
        assert!(index.is_ok());
        let Ok(index) = index else { return };
        for account in [
            "111111111111",
            "222222222222",
            "333333333333",
            "444444444444",
        ] {
            for region in ["us-east-1", "us-west-2", "eu-west-1"] {
                assert_eq!(
                    index.is_complete_for(account, region),
                    report.is_complete_for(Subject::Stacks, Some(account), Some(region)),
                    "{account} {region}"
                );
            }
        }
        assert!(index.is_complete_for("111111111111", "us-east-1"));
        assert!(!index.is_complete_for("111111111111", "us-west-2"));
        assert!(!index.is_complete_for("333333333333", "us-east-1"));
    }

    /// The public admission gate must be bound to the production fold over the
    /// actually enumerated scopes (`decision::coverage_complete_by_scopes`),
    /// never to hand-built match flags: an enumerated Partial scope rejects,
    /// the remaining complete scope for another account/region still admits,
    /// and removing a scope from the enumeration removes its match entirely so
    /// that exact scope still rejects with no cross-account recovery.
    #[test]
    fn coverage_gate_binds_enumerated_scopes_not_hand_built_flags() {
        let instances_kind =
            Kind::parse(Subject::Instances.catalog_kind()).expect("instances catalog kind parses");
        let full = CoverageReport::from_scopes(vec![
            ScopeCoverage::new(
                AccountId::parse("111111111111").expect("account id parses"),
                Region::parse("us-east-1").expect("region parses"),
                instances_kind.clone(),
                ScopeStatus::Unknown(CoverageFailure::Partial),
            ),
            ScopeCoverage::new(
                AccountId::parse("222222222222").expect("account id parses"),
                Region::parse("us-west-2").expect("region parses"),
                instances_kind,
                ScopeStatus::Complete,
            ),
        ])
        .expect("canonical coverage scopes build a report");

        // The public predicate is exactly the production fold over the
        // enumerated scopes, for every filtered and unfiltered selection.
        let gate = |account: Option<&str>, region: Option<&str>| {
            assert_eq!(
                full.is_complete_for(Subject::Instances, account, region),
                decision::coverage_complete_by_scopes(&full, Subject::Instances, account, region,),
                "is_complete_for must be coverage_complete_by_scopes",
            );
            full.is_complete_for(Subject::Instances, account, region)
        };
        assert!(!gate(None, None));
        assert!(!gate(Some("111111111111"), Some("us-east-1")));
        assert!(!gate(Some("111111111111"), Some("us-west-2")));
        assert!(gate(Some("222222222222"), Some("us-west-2")));

        // Remove the East-A scope from the enumeration: the previously Partial
        // scope is no longer listed at all, so an A-east selection matches
        // nothing and must still reject - only the enumerated complete B scope
        // admits, with no cross-account recovery.
        let removed = CoverageReport::from_scopes(vec![ScopeCoverage::new(
            AccountId::parse("222222222222").expect("account id parses"),
            Region::parse("us-west-2").expect("region parses"),
            Kind::parse(Subject::Instances.catalog_kind()).expect("kind parses"),
            ScopeStatus::Complete,
        )])
        .expect("canonical coverage scopes build a report");
        assert_eq!(
            removed.is_complete_for(Subject::Instances, Some("111111111111"), Some("us-east-1")),
            decision::coverage_complete_by_scopes(
                &removed,
                Subject::Instances,
                Some("111111111111"),
                Some("us-east-1"),
            ),
        );
        assert!(!removed.is_complete_for(
            Subject::Instances,
            Some("111111111111"),
            Some("us-east-1")
        ));
        assert!(removed.is_complete_for(Subject::Instances, None, None));
        assert!(removed.is_complete_for(
            Subject::Instances,
            Some("222222222222"),
            Some("us-west-2")
        ));
    }

    /// The same gate must bind end to end through the public capture path:
    /// building a `CapturedInventory` from enumerated scopes and projecting it
    /// yields a `CoverageReport` that the production fold admits or rejects
    /// from the real enumeration, including a scope dropped from the capture.
    #[test]
    fn captured_inventory_projection_binds_the_public_coverage_gate() {
        use inventory_read::native::NativeReadContract;
        let contract = NativeReadContract {
            endpoint_host: "fixture".to_owned(),
            endpoint_port: 5432,
            catalog_digest: [1; 32],
            database_name: "inventory".to_owned(),
            database_oid: 1,
            collation: "C".to_owned(),
            collation_version: Some("1".to_owned()),
            collation_provider: "libc".to_owned(),
            locale: Some("C".to_owned()),
            actual_collation_version: Some("1".to_owned()),
        };
        let (instances_schema, instances_field) = instances_registration();
        let instances_kind =
            Kind::parse(Subject::Instances.catalog_kind()).expect("instances kind parses");
        let capture = CapturedInventory::new(
            contract,
            vec![instances_schema.clone()],
            vec![instances_field.clone()],
            vec![
                CapturedScope::new(
                    AccountId::parse("111111111111").expect("account id parses"),
                    Region::parse("us-east-1").expect("region parses"),
                    instances_kind.clone(),
                    CapturedCoverage::Unknown(CoverageFailure::Partial),
                ),
                CapturedScope::new(
                    AccountId::parse("222222222222").expect("account id parses"),
                    Region::parse("us-west-2").expect("region parses"),
                    instances_kind,
                    CapturedCoverage::Complete,
                ),
            ],
            Vec::new(),
        )
        .expect("captured inventory with enumerated scopes builds");
        let projection =
            CapturedProjection::project(&capture, Subject::Instances).expect("projection succeeds");
        let coverage = projection.coverage();
        assert_eq!(
            coverage.is_complete_for(Subject::Instances, Some("111111111111"), Some("us-east-1")),
            decision::coverage_complete_by_scopes(
                &coverage,
                Subject::Instances,
                Some("111111111111"),
                Some("us-east-1"),
            ),
        );
        assert!(!coverage.is_complete_for(
            Subject::Instances,
            Some("111111111111"),
            Some("us-east-1")
        ));
        assert!(coverage.is_complete_for(
            Subject::Instances,
            Some("222222222222"),
            Some("us-west-2")
        ));

        let reduced_contract = NativeReadContract {
            endpoint_host: "fixture-removed".to_owned(),
            endpoint_port: 5432,
            catalog_digest: [2; 32],
            database_name: "inventory".to_owned(),
            database_oid: 1,
            collation: "C".to_owned(),
            collation_version: Some("1".to_owned()),
            collation_provider: "libc".to_owned(),
            locale: Some("C".to_owned()),
            actual_collation_version: Some("1".to_owned()),
        };
        let removed = CapturedInventory::new(
            reduced_contract,
            vec![instances_schema],
            vec![instances_field],
            vec![CapturedScope::new(
                AccountId::parse("222222222222").expect("account id parses"),
                Region::parse("us-west-2").expect("region parses"),
                Kind::parse(Subject::Instances.catalog_kind()).expect("instances kind parses"),
                CapturedCoverage::Complete,
            )],
            Vec::new(),
        )
        .expect("captured inventory with the reduced scope set builds");
        let removed_projection =
            CapturedProjection::project(&removed, Subject::Instances).expect("projection succeeds");
        let removed_coverage = removed_projection.coverage();
        // The East-A scope is no longer enumerated at all: an exact A-east
        // selection matches nothing and must still reject, while the complete
        // B scope admits.
        assert!(!removed_coverage.is_complete_for(
            Subject::Instances,
            Some("111111111111"),
            Some("us-east-1")
        ));
        assert!(removed_coverage.is_complete_for(Subject::Instances, None, None));
        assert!(removed_coverage.is_complete_for(
            Subject::Instances,
            Some("222222222222"),
            Some("us-west-2")
        ));
    }

    /// An explicit empty scope enumeration admits nothing: any selection
    /// through the public gate rejects, so a capture with no coverage can
    /// never masquerade as a complete run.
    #[test]
    fn empty_scope_enumeration_admits_nothing() {
        let contract = NativeReadContract {
            endpoint_host: "fixture-empty".to_owned(),
            endpoint_port: 5432,
            catalog_digest: [3; 32],
            database_name: "inventory".to_owned(),
            database_oid: 1,
            collation: "C".to_owned(),
            collation_version: Some("1".to_owned()),
            collation_provider: "libc".to_owned(),
            locale: Some("C".to_owned()),
            actual_collation_version: Some("1".to_owned()),
        };
        let (instances_schema, instances_field) = instances_registration();
        let capture = CapturedInventory::new(
            contract,
            vec![instances_schema],
            vec![instances_field],
            Vec::new(),
            Vec::new(),
        )
        .expect("empty capture builds");
        let projection =
            CapturedProjection::project(&capture, Subject::Instances).expect("projection succeeds");
        let coverage = projection.coverage();
        assert!(!coverage.is_complete_for(
            Subject::Instances,
            Some("111111111111"),
            Some("us-east-1")
        ));
        assert!(!coverage.is_complete_for(Subject::Instances, None, None));
    }
}
