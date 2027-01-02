use crate::iac::git_source::{SourceKey, SourceKind, SourceProvenance};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{Observation, ResourceId, ResourceKey};
use inventory_core::record::RecordError;
use inventory_sdk_runtime::Context;
use schema::{
    catalog_projection_protects_property, documented_path, lookup_property, schema_compatible,
};
use scope::{DeploymentScopeDecision, declaration_scope_decision, parse_cdk_scope_facts};
use std::sync::Arc;
use thiserror::Error;

mod cloudformation;
pub use cloudformation::CloudFormationTemplateCapture;

use crate::evidence::edge::{EdgeIndex, ReferenceState, ScopeState};
use crate::iac::cloudformation_stack::StackRecord;
use crate::iac::declared_config::{
    DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
    DeclaredConfigPreviewInput, DeclaredIdentityAuthority, UnknownReason,
    preview_declared_configurations,
};
use crate::snapshot::s05::Endpoint;

mod decimal;
pub(crate) mod decision;
mod identity;
#[cfg(kani)]
mod kani_proofs;
mod schema;
mod scope;
mod source;
mod value;

const MAX_COMPARISON_DEPTH: usize = 8;
const MAX_COMPARISON_PROPERTIES: usize = 4096;
const MAX_COMPARISON_RESULTS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComparisonUnknownReason {
    Declaration(UnknownReason),
    DeclaredPropertyAbsent,
    MissingInventoryFact,
    UnverifiedEvidence,
    IncompleteEvidence,
    ScopeEvidenceMissing,
    UnresolvedReference,
    AmbiguousReference,
    DeclarationIdentityMissing,
    DeclarationIdentityMismatch,
    DeclarationIdentityAmbiguous,
    DeclarationIdentityInvalid,
    DeclarationNotDeployable,
    DeclarationScopeUnbound,
    DeclarationScopeInvalid,
    UndocumentedProperty,
    IncomparableType,
    NumericPrecisionAmbiguous,
    SensitiveValue,
    DeclarationScopeMismatch,
    UnsupportedValueShape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclarationSourceUnknownReason {
    ProvenanceUnbound,
    AmbiguousProvenance,
    DeclarationNotFound,
    AmbiguousDeclaration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonSource {
    repository: String,
    revision: String,
    path: String,
    kind: SourceKind,
}

impl ComparisonSource {
    fn from_key(key: &SourceKey<'_>, kind: SourceKind) -> Arc<Self> {
        Arc::new(Self {
            repository: key.repository.to_owned(),
            revision: key.revision.to_owned(),
            path: key.path.to_owned(),
            kind,
        })
    }

    #[must_use]
    pub fn source_key(&self) -> SourceKey<'_> {
        SourceKey {
            repository: &self.repository,
            revision: &self.revision,
            path: &self.path,
        }
    }

    #[must_use]
    pub fn kind(&self) -> SourceKind {
        self.kind
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclarationSourceAssociation {
    SourceLinked {
        source: Arc<ComparisonSource>,
    },
    SourceUnknown {
        reason: DeclarationSourceUnknownReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyResult {
    Match,
    Mismatch,
    Unknown(ComparisonUnknownReason),
}

record! {
    #[derive(Clone, Debug)]
    pub struct PropertyComparison<'a> {
        declaration_index: usize => value,
        resource: Option<&'a ResourceKey> => value,
        observation: Option<&'a Observation> => value,
        property: &'a str => value,
        result: PropertyResult => borrow &PropertyResult,
        source_association: Arc<DeclarationSourceAssociation> => borrow &DeclarationSourceAssociation,
    }
}

impl<'a> PropertyComparison<'a> {
    #[must_use]
    pub fn source_key(&self) -> Option<SourceKey<'_>> {
        match self.source_association.as_ref() {
            DeclarationSourceAssociation::SourceLinked { source } => Some(source.source_key()),
            DeclarationSourceAssociation::SourceUnknown { .. } => None,
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ConfigComparisonCounts {
        evidence: usize => value,
        unknown: usize => value,
        conflict: usize => value,
        missing: usize => value,
    }
}

impl ConfigComparisonCounts {
    fn include(
        &mut self,
        comparison: &PropertyComparison<'_>,
    ) -> Result<(), ConfigComparisonError> {
        match comparison.result() {
            PropertyResult::Match => self.evidence = checked_count(self.evidence)?,
            PropertyResult::Mismatch => {
                self.evidence = checked_count(self.evidence)?;
                self.conflict = checked_count(self.conflict)?;
            }
            PropertyResult::Unknown(reason) => {
                self.unknown = checked_count(self.unknown)?;
                if is_missing_reason(reason) {
                    self.missing = checked_count(self.missing)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudFormationReadOnlyOptIn(());

impl CloudFormationReadOnlyOptIn {
    #[must_use]
    pub const fn explicitly_allow() -> Self {
        Self(())
    }
}

pub struct DeploymentScopedPreview<'a> {
    input: Option<DeclaredConfigPreviewInput<'a>>,
    cloudformation: Option<CloudFormationTemplateCapture>,
}

impl std::fmt::Debug for DeploymentScopedPreview<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeploymentScopedPreview")
            .field("has_input", &self.input.is_some())
            .field("cloudformation", &self.cloudformation)
            .finish()
    }
}

impl<'a> DeploymentScopedPreview<'a> {
    #[must_use]
    pub fn from_unbound_input(input: DeclaredConfigPreviewInput<'a>) -> Self {
        Self {
            input: Some(input),
            cloudformation: None,
        }
    }

    #[must_use]
    pub fn from_cloudformation_capture(capture: CloudFormationTemplateCapture) -> Self {
        Self {
            input: None,
            cloudformation: Some(capture),
        }
    }
}

record! {
    #[derive(Debug)]
    pub struct ConfigComparisonReport<'a> {
        comparisons: Box<[PropertyComparison<'a>]> => borrow &[PropertyComparison<'a>],
        source_associations: Box<[Arc<DeclarationSourceAssociation>]> => borrow &[Arc<DeclarationSourceAssociation>],
        counts: ConfigComparisonCounts => borrow &ConfigComparisonCounts,
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ConfigComparisonError {
    #[error("declared preview is invalid: {0}")]
    Preview(#[from] DeclaredConfigPreviewError),
    #[error("declared property is invalid: {0}")]
    Declaration(#[from] DeclaredConfigError),
    #[error("inventory record is invalid: {0}")]
    Inventory(#[from] RecordError),
    #[error("preview and endpoint counts differ")]
    EndpointCountMismatch,
    #[error("comparison property or result count exceeds the limit")]
    PropertyCountLimitExceeded,
    #[error("comparison result allocation failed")]
    Allocation,
    #[error("source-bound comparison input does not match its selected artifact")]
    SourceBindingInputMismatch,
    #[error("source association parsing failed")]
    SourceAssociationInvalid,
    #[error("source provenance input exceeds the association budget")]
    SourceProvenanceLimitExceeded,
    #[error("comparison count overflowed")]
    CountOverflow,
    #[error("captured deployment scope is invalid or disagrees with its stack record")]
    DeploymentScopeInvalid,
    #[error("read-only CloudFormation operation failed: {0}")]
    CloudFormationOperation(&'static str),
    #[error("CloudFormation response is malformed or incomplete")]
    CloudFormationResponseInvalid,
    #[error("CloudFormation resource mapping is ambiguous or missing")]
    CloudFormationResourceIdentityInvalid,
}

#[derive(Clone, Copy)]
pub struct ConfigComparisonInput<'input, 'a> {
    pub declaration_endpoints: &'input [Endpoint<'input>],
    pub properties: &'input [&'a str],
    pub observations: &'input [&'a Observation],
    pub index: &'input EdgeIndex<'input, 'input, 'input>,
    pub catalog: &'input RuntimeCatalog<'input>,
}

impl std::fmt::Debug for ConfigComparisonInput<'_, '_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConfigComparisonInput")
            .field("declaration_endpoints", &self.declaration_endpoints)
            .field("properties", &self.properties)
            .field("observations", &self.observations)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SourceBoundConfigComparisonInput<'input, 'a> {
    pub input: DeclaredConfigPreviewInput<'input>,
    pub artifact: crate::iac::cdk_assembly::ArtifactFile<'input>,
    pub repository: &'input str,
    pub revision: &'input str,
    pub provenance: &'input [SourceProvenance<'input>],
    pub comparison: ConfigComparisonInput<'input, 'a>,
}

#[derive(Clone, Copy)]
pub struct CloudFormationStackComparisonInput<'input, 'a> {
    pub read_only: CloudFormationReadOnlyOptIn,
    pub context: &'input Context,
    pub runtime: &'input RuntimeCatalog<'input>,
    pub stack: &'input StackRecord,
    pub comparison: ConfigComparisonInput<'input, 'a>,
}

impl std::fmt::Debug for CloudFormationStackComparisonInput<'_, '_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudFormationStackComparisonInput")
            .field("read_only", &self.read_only)
            .field("stack", &self.stack)
            .field("comparison", &self.comparison)
            .finish_non_exhaustive()
    }
}

pub async fn compare_cloudformation_stack<'input, 'a>(
    input: CloudFormationStackComparisonInput<'input, 'a>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    let capture = CloudFormationTemplateCapture::capture(
        input.read_only,
        input.context,
        input.runtime,
        input.stack,
    )
    .await?;
    let scoped = DeploymentScopedPreview::from_cloudformation_capture(capture);
    compare_declared_configurations(&scoped, input.comparison)
}

pub fn compare_declared_configurations_with_source<'input, 'a>(
    source: SourceBoundConfigComparisonInput<'input, 'a>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    let comparison = source.comparison;
    if comparison.properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    let scoped = DeploymentScopedPreview::from_unbound_input(source.input);
    let previews = preview_declared_configurations(source.input)?;
    let associations = source::bind_source_associations(&source, &previews)?;
    let mut report = compare_declared_preview_set(&scoped, &comparison, &previews)?;
    let mut source_associations =
        crate::try_vec_exact(report.comparisons.len(), ConfigComparisonError::Allocation)?;
    for comparison in &mut report.comparisons {
        let association = match associations.get(comparison.declaration_index()) {
            Some(association) => Arc::clone(association),
            None => Arc::new(DeclarationSourceAssociation::SourceUnknown {
                reason: DeclarationSourceUnknownReason::DeclarationNotFound,
            }),
        };
        comparison.source_association = Arc::clone(&association);
        source_associations.push(association);
    }
    report.source_associations = source_associations.into_boxed_slice();
    Ok(report)
}

pub fn compare_declared_configurations<'input, 'a>(
    scoped_input: &DeploymentScopedPreview<'_>,
    comparison: ConfigComparisonInput<'input, 'a>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    if comparison.properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    let previews = match (&scoped_input.cloudformation, scoped_input.input) {
        (Some(capture), _) => preview_declared_configurations(
            DeclaredConfigPreviewInput::CloudFormation(&capture.template_bytes),
        )?,
        (None, Some(input)) => preview_declared_configurations(input)?,
        (None, None) => return Err(ConfigComparisonError::CloudFormationResponseInvalid),
    };
    compare_declared_preview_set(scoped_input, &comparison, &previews)
}

fn compare_declared_preview_set<'input, 'a>(
    scoped_input: &DeploymentScopedPreview<'_>,
    comparison: &ConfigComparisonInput<'input, 'a>,
    previews: &[DeclaredConfigPreview],
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    if comparison.properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    if previews.len() != comparison.declaration_endpoints.len() {
        return Err(ConfigComparisonError::EndpointCountMismatch);
    }
    let cdk_scopes = match scoped_input.input {
        Some(DeclaredConfigPreviewInput::Cdk { manifest, .. }) => {
            Some(parse_cdk_scope_facts(manifest)?)
        }
        _ => None,
    };
    let result_count = previews
        .len()
        .checked_mul(comparison.properties.len())
        .filter(|count| *count <= MAX_COMPARISON_RESULTS)
        .ok_or(ConfigComparisonError::PropertyCountLimitExceeded)?;
    let mut comparisons = crate::try_vec_exact(result_count, ConfigComparisonError::Allocation)?;
    let mut counts = ConfigComparisonCounts {
        evidence: 0,
        unknown: 0,
        conflict: 0,
        missing: 0,
    };
    let set = PreviewSet {
        scoped_input,
        previews,
        cdk_scopes: cdk_scopes.as_ref(),
    };
    append_preview_set(
        &set,
        comparison,
        &mut ComparisonOutput {
            comparisons: &mut comparisons,
            counts: &mut counts,
        },
    )?;
    let mut source_associations =
        crate::try_vec_exact(comparisons.len(), ConfigComparisonError::Allocation)?;
    for comparison in &mut comparisons {
        let association = Arc::new(DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::ProvenanceUnbound,
        });
        comparison.source_association = Arc::clone(&association);
        source_associations.push(association);
    }
    let inner_source_associations = source_associations.into_boxed_slice();
    Ok(ConfigComparisonReport {
        comparisons: comparisons.into_boxed_slice(),
        source_associations: inner_source_associations,
        counts,
    })
}

struct PreviewSet<'s, 'i> {
    scoped_input: &'s DeploymentScopedPreview<'i>,
    previews: &'s [DeclaredConfigPreview],
    cdk_scopes: Option<&'s std::collections::BTreeMap<String, scope::DeclaredEnvironment>>,
}

fn append_preview_set<'input, 'a>(
    set: &PreviewSet<'_, '_>,
    comparison: &ConfigComparisonInput<'input, 'a>,
    output: &mut ComparisonOutput<'_, 'a>,
) -> Result<(), ConfigComparisonError> {
    let scoped_input = set.scoped_input;
    let declaration_endpoints = comparison.declaration_endpoints;
    let previews = set.previews;
    let duplicate_identities = duplicate_declaration_identities(
        previews,
        declaration_endpoints,
        scoped_input.cloudformation.as_ref(),
    )?;
    for (declaration_index, (preview, endpoint)) in
        previews.iter().zip(declaration_endpoints).enumerate()
    {
        let captured_identity = scoped_input.cloudformation.is_some();
        let source_id = match scoped_input.cloudformation.as_ref() {
            Some(capture) => captured_resource_id(Some(capture), preview.declaration_id()),
            None => identity_exact_id(&preview.identity().authority()),
        };
        let scope_decision = declaration_scope_decision(
            preview,
            &scoped_input.input,
            scoped_input.cloudformation.as_ref(),
            set.cdk_scopes,
            endpoint,
        );
        let duplicate_identity = duplicate_identities
            .get(declaration_index)
            .copied()
            .ok_or(ConfigComparisonError::CountOverflow)?;
        let declaration = PreviewDeclaration {
            preview,
            endpoint,
            scope_decision,
            declaration_index,
            source_id,
            duplicate_identity,
            captured_identity,
        };
        let resolved = resolve_preview_observation(&declaration, comparison.observations);
        append_preview_comparisons(&declaration, &resolved, comparison, output)?;
    }
    Ok(())
}

struct PreviewDeclaration<'d, 'e> {
    preview: &'d DeclaredConfigPreview,
    endpoint: &'d Endpoint<'e>,
    scope_decision: DeploymentScopeDecision,
    declaration_index: usize,
    source_id: Option<&'d str>,
    duplicate_identity: bool,
    captured_identity: bool,
}

struct ComparisonOutput<'out, 'a> {
    comparisons: &'out mut Vec<PropertyComparison<'a>>,
    counts: &'out mut ConfigComparisonCounts,
}

fn append_preview_comparisons<'input, 'a>(
    declaration: &PreviewDeclaration<'_, '_>,
    resolved: &PreviewObservation<'a>,
    input: &ConfigComparisonInput<'input, 'a>,
    output: &mut ComparisonOutput<'_, 'a>,
) -> Result<(), ConfigComparisonError> {
    match resolved {
        PreviewObservation::Found(observation) => {
            for &property in input.properties {
                let comparison = compare_observation_property(
                    declaration,
                    property,
                    observation,
                    input.index,
                    input.catalog,
                )?;
                output.counts.include(&comparison)?;
                output.comparisons.push(comparison);
            }
            Ok(())
        }
        PreviewObservation::Unknown(resource, reason) => {
            append_unknown_properties(declaration, input.properties, *resource, reason, output)
        }
    }
}

fn append_unknown_properties<'a>(
    declaration: &PreviewDeclaration<'_, '_>,
    properties: &[&'a str],
    resource: Option<&'a ResourceKey>,
    reason: &ComparisonUnknownReason,
    output: &mut ComparisonOutput<'_, 'a>,
) -> Result<(), ConfigComparisonError> {
    let declaration_index = declaration.declaration_index;
    for &property in properties {
        declaration.preview.configuration().property(property)?;
        let comparison = unknown_comparison(declaration_index, resource, property, reason.clone());
        output.counts.include(&comparison)?;
        output.comparisons.push(comparison);
    }
    Ok(())
}

#[derive(Clone)]
enum PreviewObservation<'a> {
    Found(&'a Observation),
    Unknown(Option<&'a ResourceKey>, ComparisonUnknownReason),
}

fn captured_resource_id<'a>(
    capture: Option<&'a CloudFormationTemplateCapture>,
    logical_id: &str,
) -> Option<&'a str> {
    capture?
        .resources
        .iter()
        .find(|(logical, _)| logical == logical_id)
        .and_then(|(_, physical)| physical.as_ref().map(ResourceId::as_str))
}

fn duplicate_declaration_identities<'identity, 'endpoint>(
    previews: &'identity [DeclaredConfigPreview],
    endpoints: &[Endpoint<'endpoint>],
    capture: Option<&'identity CloudFormationTemplateCapture>,
) -> Result<Vec<bool>, ConfigComparisonError> {
    let mut identities = crate::try_vec_exact(previews.len(), ConfigComparisonError::Allocation)?;
    for (index, (preview, endpoint)) in previews.iter().zip(endpoints).enumerate() {
        let resource_id = match capture {
            Some(present_capture) => {
                captured_resource_id(Some(present_capture), preview.declaration_id())
            }
            None => identity_exact_id(&preview.identity().authority()),
        };
        let Some(present_resource_id) = resource_id else {
            continue;
        };
        identities.push((*endpoint, present_resource_id, index));
    }
    identities.sort_unstable_by(
        |(left_endpoint, left_id, _), (right_endpoint, right_id, _)| {
            left_endpoint
                .cmp(right_endpoint)
                .then_with(|| left_id.cmp(right_id))
        },
    );
    let mut duplicates = crate::try_vec_exact(previews.len(), ConfigComparisonError::Allocation)?;
    duplicates.resize(previews.len(), false);
    for group in identities.chunk_by(
        |(left_endpoint, left_id, _), (right_endpoint, right_id, _)| {
            left_endpoint == right_endpoint && left_id == right_id
        },
    ) {
        if group.len() < 2 {
            continue;
        }
        mark_duplicate_group(&mut duplicates, group);
    }
    Ok(duplicates)
}

fn mark_duplicate_group(duplicates: &mut [bool], group: &[(Endpoint<'_>, &str, usize)]) {
    for (_, _, index) in group {
        if let Some(duplicate) = duplicates.get_mut(*index) {
            *duplicate = true;
        }
    }
}

fn identity_exact_id<'a>(authority: &DeclaredIdentityAuthority<'a>) -> Option<&'a str> {
    match authority {
        DeclaredIdentityAuthority::CloudFormationPhysicalId(id)
        | DeclaredIdentityAuthority::CdkPhysicalId(id)
        | DeclaredIdentityAuthority::TerraformManagedId(id)
        | DeclaredIdentityAuthority::OpenTofuManagedId(id)
        | DeclaredIdentityAuthority::PulumiCustomId(id) => Some(id.as_str()),
        DeclaredIdentityAuthority::Missing
        | DeclaredIdentityAuthority::Invalid
        | DeclaredIdentityAuthority::NonDeployable => None,
    }
}

fn resolve_preview_observation<'a>(
    declaration: &PreviewDeclaration<'_, '_>,
    observations: &[&'a Observation],
) -> PreviewObservation<'a> {
    let declaration_endpoint = declaration.endpoint;
    let scope_error = match declaration.scope_decision {
        DeploymentScopeDecision::Unbound => Some(ComparisonUnknownReason::DeclarationScopeUnbound),
        DeploymentScopeDecision::Invalid => Some(ComparisonUnknownReason::DeclarationScopeInvalid),
        DeploymentScopeDecision::Mismatch => {
            Some(ComparisonUnknownReason::DeclarationScopeMismatch)
        }
        DeploymentScopeDecision::Matches => None,
    };
    if let Some(reason) = scope_error {
        return PreviewObservation::Unknown(None, reason);
    }
    let inner_source_id = match (
        declaration.source_id,
        declaration.captured_identity,
        declaration.preview.identity().authority(),
    ) {
        (Some(id), _, _) => id,
        (None, true, _) => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationIdentityMissing,
            );
        }
        (
            None,
            false,
            DeclaredIdentityAuthority::CloudFormationPhysicalId(id)
            | DeclaredIdentityAuthority::CdkPhysicalId(id)
            | DeclaredIdentityAuthority::TerraformManagedId(id)
            | DeclaredIdentityAuthority::OpenTofuManagedId(id)
            | DeclaredIdentityAuthority::PulumiCustomId(id),
        ) => id.as_str(),
        (None, false, DeclaredIdentityAuthority::Missing) => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationIdentityMissing,
            );
        }
        (None, false, DeclaredIdentityAuthority::Invalid) => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationIdentityInvalid,
            );
        }
        (None, false, DeclaredIdentityAuthority::NonDeployable) => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationNotDeployable,
            );
        }
    };
    if declaration_endpoint.id() != inner_source_id {
        return PreviewObservation::Unknown(
            None,
            ComparisonUnknownReason::DeclarationIdentityMismatch,
        );
    }
    if declaration.duplicate_identity {
        return PreviewObservation::Unknown(
            None,
            ComparisonUnknownReason::DeclarationIdentityAmbiguous,
        );
    }
    matching_observation(declaration_endpoint, inner_source_id, observations)
}

fn matching_observation<'a>(
    declaration_endpoint: &Endpoint<'_>,
    inner_source_id: &str,
    observations: &[&'a Observation],
) -> PreviewObservation<'a> {
    let mut matching = observations.iter().copied().filter(|observation| {
        observation_endpoint(observation).as_ref() == Some(declaration_endpoint)
    });
    let Some(observation) = matching.next() else {
        let reason = if observations
            .iter()
            .any(|observation| observation.key().id.as_str() == inner_source_id)
        {
            ComparisonUnknownReason::DeclarationIdentityMismatch
        } else {
            ComparisonUnknownReason::MissingInventoryFact
        };
        return PreviewObservation::Unknown(None, reason);
    };
    if matching.next().is_some() {
        return PreviewObservation::Unknown(
            None,
            ComparisonUnknownReason::DeclarationIdentityAmbiguous,
        );
    }
    PreviewObservation::Found(observation)
}

fn compare_observation_property<'a>(
    declaration: &PreviewDeclaration<'_, '_>,
    property: &'a str,
    observation: &'a Observation,
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<PropertyComparison<'a>, ConfigComparisonError> {
    let configuration = declaration.preview.configuration();
    let declaration_index = declaration.declaration_index;
    let declared = configuration.property(property)?;
    let endpoint = observation_endpoint(observation);
    let identity_matches = endpoint.is_some_and(|inner_endpoint| {
        decision::declaration_endpoint_admitted(declaration.endpoint == &inner_endpoint, true)
    });
    let scope_state =
        endpoint.map(|inner_endpoint| index.neighborhood(inner_endpoint).scope_state());
    let reference_state = endpoint.map(|inner_endpoint| index.reference_state(inner_endpoint));
    let reference_complete = reference_state == Some(ReferenceState::Complete);
    let scope_complete = scope_state == Some(ScopeState::Complete);
    if !identity_matches {
        return unknown_property(
            declaration_index,
            Some(observation.key()),
            property,
            ComparisonUnknownReason::DeclarationIdentityMismatch,
        );
    }
    if !identity::resource_type_matches_kind(
        configuration.resource_type(),
        observation.key().kind.as_str(),
    ) {
        return unknown_property(
            declaration_index,
            Some(observation.key()),
            property,
            ComparisonUnknownReason::IncomparableType,
        );
    }
    if catalog_projection_protects_property(catalog, &observation.key().kind, property) {
        return unknown_property(
            declaration_index,
            Some(observation.key()),
            property,
            ComparisonUnknownReason::SensitiveValue,
        );
    }
    if !decision::indexed_evidence_admitted(reference_complete, scope_complete) {
        let reason = match (reference_state, scope_state) {
            (Some(ReferenceState::Ambiguous), _) => ComparisonUnknownReason::AmbiguousReference,
            (Some(ReferenceState::Unresolved), _) => ComparisonUnknownReason::UnresolvedReference,
            (_, Some(ScopeState::Missing)) => ComparisonUnknownReason::ScopeEvidenceMissing,
            (Some(ReferenceState::UnverifiedClaim), _) => {
                ComparisonUnknownReason::UnverifiedEvidence
            }
            _ => ComparisonUnknownReason::IncompleteEvidence,
        };
        return unknown_property(declaration_index, Some(observation.key()), property, reason);
    }
    let Some((path, scalar)) = documented_path(catalog, observation.key().kind.as_str(), property)
    else {
        return unknown_property(
            declaration_index,
            Some(observation.key()),
            property,
            ComparisonUnknownReason::UndocumentedProperty,
        );
    };
    if !schema_compatible(&declared, scalar) {
        return unknown_property(
            declaration_index,
            Some(observation.key()),
            property,
            ComparisonUnknownReason::IncomparableType,
        );
    }
    if scope_state != Some(ScopeState::Complete) {
        let reason = if scope_state == Some(ScopeState::Missing) {
            ComparisonUnknownReason::ScopeEvidenceMissing
        } else {
            ComparisonUnknownReason::IncompleteEvidence
        };
        return unknown_property(declaration_index, Some(observation.key()), property, reason);
    }
    let observed = lookup_property(observation.record().root(), path)?;
    let result = value::compare_values(declared, observed, 0)?;
    let comparison_observation =
        matches!(&result, PropertyResult::Match | PropertyResult::Mismatch).then_some(observation);
    Ok(PropertyComparison {
        declaration_index,
        resource: Some(observation.key()),
        observation: comparison_observation,
        property,
        result,
        source_association: Arc::new(DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::ProvenanceUnbound,
        }),
    })
}

fn unknown_property<'a>(
    declaration_index: usize,
    resource: Option<&'a ResourceKey>,
    property: &'a str,
    reason: ComparisonUnknownReason,
) -> Result<PropertyComparison<'a>, ConfigComparisonError> {
    Ok(unknown_comparison(
        declaration_index,
        resource,
        property,
        reason,
    ))
}

fn observation_endpoint(observation: &Observation) -> Option<Endpoint<'_>> {
    let key = observation.key();
    Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
    .ok()
}

fn unknown_comparison<'a>(
    declaration_index: usize,
    resource: Option<&'a ResourceKey>,
    property: &'a str,
    reason: ComparisonUnknownReason,
) -> PropertyComparison<'a> {
    PropertyComparison {
        declaration_index,
        resource,
        observation: None,
        property,
        result: PropertyResult::Unknown(reason),
        source_association: Arc::new(DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::ProvenanceUnbound,
        }),
    }
}

fn checked_count(count: usize) -> Result<usize, ConfigComparisonError> {
    count
        .checked_add(1)
        .ok_or(ConfigComparisonError::CountOverflow)
}

fn is_missing_reason(reason: &ComparisonUnknownReason) -> bool {
    matches!(
        reason,
        ComparisonUnknownReason::MissingInventoryFact
            | ComparisonUnknownReason::ScopeEvidenceMissing
            | ComparisonUnknownReason::DeclarationIdentityMissing
            | ComparisonUnknownReason::DeclarationIdentityMismatch
            | ComparisonUnknownReason::DeclarationIdentityAmbiguous
            | ComparisonUnknownReason::DeclaredPropertyAbsent
            | ComparisonUnknownReason::Declaration(UnknownReason::UnsupportedExpression)
    )
}
