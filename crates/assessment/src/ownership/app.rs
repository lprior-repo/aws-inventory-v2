use inventory_core::inventory::{Relation, ResourceKey};
use std::collections::BTreeSet;
use thiserror::Error;

mod decision;
pub(super) use decision::mapping_authorized;
#[cfg(inventory_verus)]
pub(super) use decision::mapping_authorized_spec;
mod grouping;
mod inventory_binding;

pub use inventory_binding::{
    InventoryBoundApplicationGrouping, InventoryBoundGroupingError,
    group_applications_with_inventory,
};

pub const MAX_APPLICATION_ID_BYTES: usize = 256;
pub const MAX_CATALOG_ID_BYTES: usize = 256;
pub const MAX_SERVICE_ID_BYTES: usize = 256;
pub const MAX_ENVIRONMENT_ID_BYTES: usize = 128;
pub const MAX_TEAM_ID_BYTES: usize = 128;
pub const MAX_SOURCE_REF_BYTES: usize = 256;
pub const MAX_APPLICATION_NAME_BYTES: usize = 256;
pub const MAX_APPLICATION_INPUTS: usize = 1_000;
pub const MAX_APPLICATIONS_PER_WORKLOAD: usize = 2;
pub const MAX_APPLICATION_EVIDENCE_ITEMS: usize = 4_096;
pub const MAX_STACK_MEMBERS: usize = 1_000;
pub const MAX_SIMILAR_NAME_REJECTIONS: usize = 4_096;

fn valid_identifier(value: &str, max_bytes: usize) -> bool {
    !value.is_empty() && value.len() <= max_bytes && !value.chars().any(char::is_control)
}

macro_rules! identifier_type {
    ($name:ident, $max:ident, $error:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn parse(value: &str) -> Result<Self, AppError> {
                if valid_identifier(value, $max) {
                    Ok(Self(value.to_owned()))
                } else {
                    Err(AppError::$error)
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

identifier_type!(
    ApplicationId,
    MAX_APPLICATION_ID_BYTES,
    InvalidApplicationId
);
identifier_type!(ServiceCatalogId, MAX_CATALOG_ID_BYTES, InvalidCatalogId);
identifier_type!(ServiceId, MAX_SERVICE_ID_BYTES, InvalidServiceId);
identifier_type!(
    EnvironmentId,
    MAX_ENVIRONMENT_ID_BYTES,
    InvalidEnvironmentId
);
identifier_type!(TeamId, MAX_TEAM_ID_BYTES, InvalidTeamId);
identifier_type!(SourceRef, MAX_SOURCE_REF_BYTES, InvalidMappingSource);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

impl CatalogCoverage {
    pub(crate) const fn is_complete(self) -> bool {
        matches!(self, Self::Complete)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApplicationEvidenceSource {
    ServiceCatalog,
    ApprovedTagMapping,
    StackRelationship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

impl EvidenceCoverage {
    fn is_complete(self) -> bool {
        self == Self::Complete
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationEvidenceGap {
    resource: ResourceKey,
    source: ApplicationEvidenceSource,
    coverage: EvidenceCoverage,
}

impl ApplicationEvidenceGap {
    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub const fn source(&self) -> ApplicationEvidenceSource {
        self.source
    }

    pub const fn coverage(&self) -> EvidenceCoverage {
        self.coverage
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    catalog_id: ServiceCatalogId,
    service_id: ServiceId,
    application_id: ApplicationId,
    environment_id: Option<EnvironmentId>,
    source_ref: SourceRef,
}

impl CatalogEntry {
    pub fn new(
        catalog_id: ServiceCatalogId,
        service_id: ServiceId,
        application_id: ApplicationId,
        environment_id: Option<EnvironmentId>,
        source_ref: SourceRef,
    ) -> Self {
        Self {
            catalog_id,
            service_id,
            application_id,
            environment_id,
            source_ref,
        }
    }

    pub fn catalog_id(&self) -> &ServiceCatalogId {
        &self.catalog_id
    }

    pub fn service_id(&self) -> &ServiceId {
        &self.service_id
    }

    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn environment_id(&self) -> Option<&EnvironmentId> {
        self.environment_id.as_ref()
    }

    pub fn source_ref(&self) -> &SourceRef {
        &self.source_ref
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceCatalogRef {
    catalog_id: ServiceCatalogId,
    entries: Box<[CatalogEntry]>,
    coverage: CatalogCoverage,
}

impl ServiceCatalogRef {
    pub fn new(
        catalog_id: ServiceCatalogId,
        entries: Vec<CatalogEntry>,
        coverage: CatalogCoverage,
    ) -> Result<Self, AppError> {
        if entries.len() > MAX_APPLICATION_EVIDENCE_ITEMS {
            return Err(AppError::TooManyEvidenceItems);
        }
        if entries.iter().any(|entry| entry.catalog_id != catalog_id) {
            return Err(AppError::ConflictingCatalogEntry);
        }
        Ok(Self {
            catalog_id,
            entries: entries.into_boxed_slice(),
            coverage,
        })
    }

    pub fn catalog_id(&self) -> &ServiceCatalogId {
        &self.catalog_id
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    pub const fn coverage(&self) -> CatalogCoverage {
        self.coverage
    }

    fn contains(&self, candidate: &CatalogEntry) -> bool {
        self.entries.iter().any(|entry| entry == candidate)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovedMapping {
    mapping_id: String,
    application_id: ApplicationId,
    service_id: ServiceId,
    environment_id: Option<EnvironmentId>,
    source_ref: SourceRef,
    verified: bool,
}

impl ApprovedMapping {
    pub fn new(
        mapping_id: String,
        application_id: ApplicationId,
        service_id: ServiceId,
        environment_id: Option<EnvironmentId>,
        source_ref: SourceRef,
        verified: bool,
    ) -> Result<Self, AppError> {
        if !valid_identifier(&mapping_id, MAX_SOURCE_REF_BYTES) {
            return Err(AppError::InvalidMappingSource);
        }
        Ok(Self {
            mapping_id,
            application_id,
            service_id,
            environment_id,
            source_ref,
            verified,
        })
    }

    pub fn mapping_id(&self) -> &str {
        &self.mapping_id
    }

    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn service_id(&self) -> &ServiceId {
        &self.service_id
    }

    pub fn environment_id(&self) -> Option<&EnvironmentId> {
        self.environment_id.as_ref()
    }

    pub fn source_ref(&self) -> &SourceRef {
        &self.source_ref
    }

    pub const fn verified(&self) -> bool {
        self.verified
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRelationship {
    stack_id: String,
    application_id: ApplicationId,
    service_id: ServiceId,
    environment_id: Option<EnvironmentId>,
    resources: Box<[ResourceKey]>,
    source_ref: SourceRef,
}

impl StackRelationship {
    pub fn new(
        stack_id: String,
        application_id: ApplicationId,
        service_id: ServiceId,
        environment_id: Option<EnvironmentId>,
        resources: Vec<ResourceKey>,
        source_ref: SourceRef,
    ) -> Result<Self, AppError> {
        if !valid_identifier(&stack_id, MAX_SOURCE_REF_BYTES)
            || !valid_identifier(source_ref.as_str(), MAX_SOURCE_REF_BYTES)
        {
            return Err(AppError::InvalidStackReference);
        }
        if resources.is_empty() || resources.len() > MAX_STACK_MEMBERS {
            return Err(AppError::InvalidStackReference);
        }
        let mut unique = BTreeSet::new();
        if resources
            .iter()
            .any(|resource| !unique.insert(resource.clone()))
        {
            return Err(AppError::DuplicateMember);
        }
        Ok(Self {
            stack_id,
            application_id,
            service_id,
            environment_id,
            resources: resources.into_boxed_slice(),
            source_ref,
        })
    }

    pub fn stack_id(&self) -> &str {
        &self.stack_id
    }

    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn service_id(&self) -> &ServiceId {
        &self.service_id
    }

    pub fn environment_id(&self) -> Option<&EnvironmentId> {
        self.environment_id.as_ref()
    }

    pub fn resources(&self) -> &[ResourceKey] {
        &self.resources
    }

    pub fn source_ref(&self) -> &SourceRef {
        &self.source_ref
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRelationEvidence {
    stack_id: String,
    application_id: ApplicationId,
    service_id: ServiceId,
    environment_id: Option<EnvironmentId>,
    relation: Relation,
    source_ref: SourceRef,
}

impl StackRelationEvidence {
    pub fn new(
        stack_id: String,
        application_id: ApplicationId,
        service_id: ServiceId,
        environment_id: Option<EnvironmentId>,
        relation: Relation,
        source_ref: SourceRef,
    ) -> Result<Self, AppError> {
        if !valid_identifier(&stack_id, MAX_SOURCE_REF_BYTES)
            || !valid_identifier(source_ref.as_str(), MAX_SOURCE_REF_BYTES)
        {
            return Err(AppError::InvalidStackReference);
        }
        Ok(Self {
            stack_id,
            application_id,
            service_id,
            environment_id,
            relation,
            source_ref,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationMembershipInput {
    resource: ResourceKey,
    service_name: String,
    catalog_entries: Box<[CatalogEntry]>,
    approved_mappings: Box<[ApprovedMapping]>,
    stack_relations: Box<[StackRelationEvidence]>,
    mapping_coverage: EvidenceCoverage,
    stack_coverage: EvidenceCoverage,
}

impl ApplicationMembershipInput {
    pub fn new(
        resource: ResourceKey,
        service_name: String,
        catalog_entries: Vec<CatalogEntry>,
        approved_mappings: Vec<ApprovedMapping>,
        stack_relations: Vec<StackRelationEvidence>,
        mapping_coverage: EvidenceCoverage,
        stack_coverage: EvidenceCoverage,
    ) -> Result<Self, AppError> {
        if !valid_identifier(&service_name, MAX_APPLICATION_NAME_BYTES) {
            return Err(AppError::InvalidServiceName);
        }
        let count = catalog_entries
            .len()
            .checked_add(approved_mappings.len())
            .and_then(|total| total.checked_add(stack_relations.len()))
            .ok_or(AppError::TooManyEvidenceItems)?;
        if count > MAX_APPLICATION_EVIDENCE_ITEMS {
            return Err(AppError::TooManyEvidenceItems);
        }
        Ok(Self {
            resource,
            service_name,
            catalog_entries: catalog_entries.into_boxed_slice(),
            approved_mappings: approved_mappings.into_boxed_slice(),
            stack_relations: stack_relations.into_boxed_slice(),
            mapping_coverage,
            stack_coverage,
        })
    }

    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub fn service_name(&self) -> &str {
        &self.service_name
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ApplicationProvenance {
    DeclaredServiceCatalog {
        catalog_id: ServiceCatalogId,
        service_id: String,
        source_ref: SourceRef,
    },
    ApprovedTagMapping {
        mapping_id: String,
        source_ref: SourceRef,
    },
    StackRelation {
        relation: Relation,
        stack_id: String,
        source_ref: SourceRef,
    },
}

impl ApplicationProvenance {
    fn sort_key(&self) -> (u8, &str, &str, &str) {
        match self {
            Self::DeclaredServiceCatalog {
                catalog_id,
                service_id,
                source_ref,
            } => (0, catalog_id.as_str(), service_id, source_ref.as_str()),
            Self::ApprovedTagMapping {
                mapping_id,
                source_ref,
            } => (1, mapping_id, "", source_ref.as_str()),
            Self::StackRelation {
                relation,
                stack_id,
                source_ref,
            } => (2, stack_id, relation.as_str(), source_ref.as_str()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationMember {
    resource: ResourceKey,
    region: String,
    provenance: ApplicationProvenance,
}

impl ApplicationMember {
    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub fn region(&self) -> &str {
        &self.region
    }

    pub fn provenance(&self) -> &ApplicationProvenance {
        &self.provenance
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationGroup {
    application_id: ApplicationId,
    environment_id: Option<EnvironmentId>,
    service_id: ServiceId,
    members: Box<[ApplicationMember]>,
    provenance: Box<[ApplicationProvenance]>,
    member_provenance: Box<[(ResourceKey, Box<[ApplicationProvenance]>)]>,
}

impl ApplicationGroup {
    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn environment_id(&self) -> Option<&EnvironmentId> {
        self.environment_id.as_ref()
    }

    pub fn service_id(&self) -> &ServiceId {
        &self.service_id
    }

    pub fn members(&self) -> &[ApplicationMember] {
        &self.members
    }

    pub fn provenance(&self) -> &[ApplicationProvenance] {
        &self.provenance
    }

    pub fn provenance_for(&self, resource: &ResourceKey) -> &[ApplicationProvenance] {
        self.member_provenance
            .binary_search_by(|(member, _)| member.cmp(resource))
            .ok()
            .and_then(|index| self.member_provenance.get(index))
            .map_or(&[], |(_, provenance)| provenance)
    }

    pub fn contains_resource(&self, resource: &ResourceKey) -> bool {
        self.members
            .binary_search_by(|member| member.resource.cmp(resource))
            .is_ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApplicationCandidateRef {
    application_id: ApplicationId,
    environment_id: Option<EnvironmentId>,
    service_id: ServiceId,
    provenance: ApplicationProvenance,
}

impl ApplicationCandidateRef {
    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn environment_id(&self) -> Option<&EnvironmentId> {
        self.environment_id.as_ref()
    }

    pub fn service_id(&self) -> &ServiceId {
        &self.service_id
    }

    pub fn provenance(&self) -> &ApplicationProvenance {
        &self.provenance
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApplicationRejection {
    SimilarNameOnly {
        names: [String; 2],
        regions: [String; 2],
        resources: [ResourceKey; 2],
    },
    UnverifiedMapping {
        resource: ResourceKey,
        mapping_id: String,
    },
    UnverifiedStackRelation {
        resource: ResourceKey,
        stack_id: String,
    },
    UndeclaredCatalogEntry {
        resource: ResourceKey,
        catalog_id: ServiceCatalogId,
        service_id: ServiceId,
    },
    ConflictingCatalogDeclaration {
        resource: ResourceKey,
        candidates: Box<[ApplicationCandidateRef]>,
    },
    ConflictingMembershipCandidates {
        resource: ResourceKey,
        candidates: Box<[ApplicationCandidateRef]>,
    },
    ConflictingServiceMembership {
        service_id: ServiceId,
        environment_id: Option<EnvironmentId>,
        resources: Box<[ResourceKey]>,
        candidates: Box<[ApplicationCandidateRef]>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationGroupingOutcome {
    groups: Box<[ApplicationGroup]>,
    rejected: Box<[ApplicationRejection]>,
    unknown: Box<[ResourceKey]>,
    evaluated_resources: Box<[ResourceKey]>,
    group_indices: Box<[Option<usize>]>,
    conflicting_resources: Box<[ResourceKey]>,
    evidence_gaps: Box<[ApplicationEvidenceGap]>,
    catalog_coverage: CatalogCoverage,
}

impl ApplicationGroupingOutcome {
    pub(crate) fn group_for(&self, resource: &ResourceKey) -> Option<&ApplicationGroup> {
        let resource_index = self.evaluated_resources.binary_search(resource).ok()?;
        let group_index = self.group_indices.get(resource_index).copied().flatten()?;
        self.groups.get(group_index)
    }

    pub fn evaluated_resources(&self) -> &[ResourceKey] {
        &self.evaluated_resources
    }

    pub fn catalog_coverage(&self) -> &CatalogCoverage {
        &self.catalog_coverage
    }

    pub fn classify_members<'a>(
        &'a self,
        left: &ResourceKey,
        right: &ResourceKey,
    ) -> ApplicationMatch<'a> {
        let left_conflicted = self
            .conflicting_resources
            .iter()
            .any(|resource| resource == left);
        let right_conflicted = self
            .conflicting_resources
            .iter()
            .any(|resource| resource == right);
        if left_conflicted || right_conflicted {
            return ApplicationMatch::Unresolved {
                left: left_conflicted || self.unresolved_resource(left),
                right: right_conflicted || self.unresolved_resource(right),
            };
        }
        if let Some(group) = self.groups.iter().find(|group| {
            decision::group_contains_both(
                group.contains_resource(left),
                group.contains_resource(right),
                !self
                    .conflicting_resources
                    .iter()
                    .any(|resource| resource == left)
                    && !self
                        .conflicting_resources
                        .iter()
                        .any(|resource| resource == right),
            )
        }) {
            return ApplicationMatch::ProvenanceBackedGroup(group);
        }
        let left_unknown = self.unresolved_resource(left);
        let right_unknown = self.unresolved_resource(right);
        if left_unknown || right_unknown {
            return ApplicationMatch::Unresolved {
                left: left_unknown,
                right: right_unknown,
            };
        }
        if self.rejected.iter().any(|rejection| {
            matches!(
                rejection,
                ApplicationRejection::SimilarNameOnly { resources, .. }
                    if (resources.first() == Some(left) && resources.get(1) == Some(right))
                        || (resources.first() == Some(right) && resources.get(1) == Some(left))
            )
        }) {
            ApplicationMatch::SimilarNameOnly
        } else {
            ApplicationMatch::Unrelated
        }
    }

    fn unresolved_resource(&self, resource: &ResourceKey) -> bool {
        if !self
            .evaluated_resources
            .iter()
            .any(|evaluated| evaluated == resource)
        {
            return true;
        }
        if !self.unknown.iter().any(|unknown| unknown == resource) {
            return false;
        }
        if self
            .conflicting_resources
            .iter()
            .any(|conflicted| conflicted == resource)
            || self.rejected.iter().any(|rejection| match rejection {
                ApplicationRejection::UnverifiedMapping {
                    resource: rejected, ..
                }
                | ApplicationRejection::UnverifiedStackRelation {
                    resource: rejected, ..
                }
                | ApplicationRejection::UndeclaredCatalogEntry {
                    resource: rejected, ..
                }
                | ApplicationRejection::ConflictingCatalogDeclaration {
                    resource: rejected, ..
                }
                | ApplicationRejection::ConflictingMembershipCandidates {
                    resource: rejected,
                    ..
                } => rejected == resource,
                ApplicationRejection::ConflictingServiceMembership { resources, .. } => {
                    resources.iter().any(|rejected| rejected == resource)
                }
                ApplicationRejection::SimilarNameOnly { .. } => false,
            })
        {
            return true;
        }
        self.evidence_gaps
            .iter()
            .any(|gap| &gap.resource == resource)
            || self.rejected.iter().any(|rejection| match rejection {
                ApplicationRejection::SimilarNameOnly { .. } => false,
                ApplicationRejection::UnverifiedMapping {
                    resource: rejected, ..
                }
                | ApplicationRejection::UnverifiedStackRelation {
                    resource: rejected, ..
                }
                | ApplicationRejection::UndeclaredCatalogEntry {
                    resource: rejected, ..
                }
                | ApplicationRejection::ConflictingCatalogDeclaration {
                    resource: rejected, ..
                }
                | ApplicationRejection::ConflictingMembershipCandidates {
                    resource: rejected,
                    ..
                } => rejected == resource,
                ApplicationRejection::ConflictingServiceMembership { resources, .. } => {
                    resources.iter().any(|rejected| rejected == resource)
                }
            })
    }

    pub fn groups(&self) -> &[ApplicationGroup] {
        &self.groups
    }

    pub fn rejected(&self) -> &[ApplicationRejection] {
        &self.rejected
    }

    pub fn unknown(&self) -> &[ResourceKey] {
        &self.unknown
    }

    pub fn evidence_gaps(&self) -> &[ApplicationEvidenceGap] {
        &self.evidence_gaps
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationMatch<'a> {
    ProvenanceBackedGroup(&'a ApplicationGroup),
    SimilarNameOnly,
    Unresolved { left: bool, right: bool },
    Unrelated,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AppError {
    #[error("invalid application id")]
    InvalidApplicationId,
    #[error("invalid catalog id")]
    InvalidCatalogId,
    #[error("invalid service id")]
    InvalidServiceId,
    #[error("invalid environment id")]
    InvalidEnvironmentId,
    #[error("invalid team id")]
    InvalidTeamId,
    #[error("invalid mapping source reference")]
    InvalidMappingSource,
    #[error("invalid stack reference")]
    InvalidStackReference,
    #[error("invalid service name")]
    InvalidServiceName,
    #[error("too many membership inputs")]
    TooManyInputs,
    #[error("too many evidence items")]
    TooManyEvidenceItems,
    #[error("more than two applications in one workload: observed {observed}, maximum {max}")]
    TooManyApplications { observed: usize, max: usize },
    #[error("duplicate resource membership")]
    DuplicateMember,
    #[error("conflicting service catalog declaration")]
    ConflictingCatalogEntry,
    #[error("ownership strategy policy is incomplete")]
    InvalidPolicy,
    #[error("too many unresolved similar-name pairs")]
    TooManySimilarNameRejections,
}

pub use grouping::group_applications;
