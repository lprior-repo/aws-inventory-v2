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
    DeclaredConfigPreviewInput, DeclaredConfiguration, DeclaredIdentityAuthority, UnknownReason,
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
    fn from_key(key: SourceKey<'_>, kind: SourceKind) -> Arc<Self> {
        Arc::new(Self {
            repository: key.repository.to_owned(),
            revision: key.revision.to_owned(),
            path: key.path.to_owned(),
            kind,
        })
    }

    pub fn source_key(&self) -> SourceKey<'_> {
        SourceKey {
            repository: &self.repository,
            revision: &self.revision,
            path: &self.path,
        }
    }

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

#[derive(Clone, Debug)]
pub struct PropertyComparison<'a> {
    declaration_index: usize,
    resource: Option<&'a ResourceKey>,
    observation: Option<&'a Observation>,
    property: &'a str,
    result: PropertyResult,
    source_association: Arc<DeclarationSourceAssociation>,
}

impl<'a> PropertyComparison<'a> {
    pub fn declaration_index(&self) -> usize {
        self.declaration_index
    }

    pub fn resource(&self) -> Option<&'a ResourceKey> {
        self.resource
    }

    pub fn property(&self) -> &'a str {
        self.property
    }

    pub fn observation(&self) -> Option<&'a Observation> {
        self.observation
    }

    pub fn result(&self) -> &PropertyResult {
        &self.result
    }

    pub fn source_association(&self) -> &DeclarationSourceAssociation {
        &self.source_association
    }

    pub fn source_key(&self) -> Option<SourceKey<'_>> {
        match self.source_association.as_ref() {
            DeclarationSourceAssociation::SourceLinked { source } => Some(source.source_key()),
            DeclarationSourceAssociation::SourceUnknown { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigComparisonCounts {
    evidence: usize,
    unknown: usize,
    conflict: usize,
    missing: usize,
}

impl ConfigComparisonCounts {
    pub fn evidence(&self) -> usize {
        self.evidence
    }
    pub fn unknown(&self) -> usize {
        self.unknown
    }
    pub fn conflict(&self) -> usize {
        self.conflict
    }
    pub fn missing(&self) -> usize {
        self.missing
    }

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
    pub fn from_unbound_input(input: DeclaredConfigPreviewInput<'a>) -> Self {
        Self {
            input: Some(input),
            cloudformation: None,
        }
    }

    pub fn from_cloudformation_capture(capture: CloudFormationTemplateCapture) -> Self {
        Self {
            input: None,
            cloudformation: Some(capture),
        }
    }
}

#[derive(Debug)]
pub struct ConfigComparisonReport<'a> {
    comparisons: Box<[PropertyComparison<'a>]>,
    source_associations: Box<[Arc<DeclarationSourceAssociation>]>,
    counts: ConfigComparisonCounts,
}

impl<'a> ConfigComparisonReport<'a> {
    pub fn comparisons(&self) -> &[PropertyComparison<'a>] {
        &self.comparisons
    }
    pub fn source_associations(&self) -> &[Arc<DeclarationSourceAssociation>] {
        &self.source_associations
    }
    pub fn counts(&self) -> &ConfigComparisonCounts {
        &self.counts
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

#[allow(clippy::too_many_arguments)]
pub async fn compare_cloudformation_stack<'a>(
    _read_only: CloudFormationReadOnlyOptIn,
    context: &Context,
    runtime: &RuntimeCatalog<'_>,
    stack: &StackRecord,
    declaration_endpoints: &[Endpoint<'_>],
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    let capture =
        CloudFormationTemplateCapture::capture(_read_only, context, runtime, stack).await?;
    let scoped = DeploymentScopedPreview::from_cloudformation_capture(capture);
    compare_declared_configurations(
        &scoped,
        declaration_endpoints,
        properties,
        observations,
        index,
        catalog,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compare_declared_configurations_with_source<'a>(
    input: DeclaredConfigPreviewInput<'a>,
    artifact: crate::iac::cdk_assembly::ArtifactFile<'a>,
    repository: &'a str,
    revision: &'a str,
    provenance: &[SourceProvenance<'_>],
    declaration_endpoints: &[Endpoint<'_>],
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    if properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    let scoped = DeploymentScopedPreview::from_unbound_input(input);
    let previews = preview_declared_configurations(input)?;
    let associations = source::bind_source_associations(
        input, artifact, repository, revision, provenance, &previews,
    )?;
    let mut report = compare_declared_preview_set(
        &scoped,
        declaration_endpoints,
        properties,
        observations,
        index,
        catalog,
        &previews,
    )?;
    let mut source_associations = Vec::new();
    source_associations
        .try_reserve_exact(report.comparisons.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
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

#[allow(clippy::too_many_arguments)]
pub fn compare_declared_configurations<'a>(
    scoped_input: &DeploymentScopedPreview<'_>,
    declaration_endpoints: &[Endpoint<'_>],
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    if properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    let previews = match (&scoped_input.cloudformation, scoped_input.input) {
        (Some(capture), _) => preview_declared_configurations(
            DeclaredConfigPreviewInput::CloudFormation(&capture.template_bytes),
        )?,
        (None, Some(input)) => preview_declared_configurations(input)?,
        (None, None) => return Err(ConfigComparisonError::CloudFormationResponseInvalid),
    };
    compare_declared_preview_set(
        scoped_input,
        declaration_endpoints,
        properties,
        observations,
        index,
        catalog,
        &previews,
    )
}

fn compare_declared_preview_set<'a>(
    scoped_input: &DeploymentScopedPreview<'_>,
    declaration_endpoints: &[Endpoint<'_>],
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
    previews: &[DeclaredConfigPreview],
) -> Result<ConfigComparisonReport<'a>, ConfigComparisonError> {
    if properties.len() > MAX_COMPARISON_PROPERTIES {
        return Err(ConfigComparisonError::PropertyCountLimitExceeded);
    }
    if previews.len() != declaration_endpoints.len() {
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
        .checked_mul(properties.len())
        .filter(|count| *count <= MAX_COMPARISON_RESULTS)
        .ok_or(ConfigComparisonError::PropertyCountLimitExceeded)?;
    let mut comparisons = Vec::new();
    comparisons
        .try_reserve_exact(result_count)
        .map_err(|_| ConfigComparisonError::Allocation)?;
    let mut counts = ConfigComparisonCounts {
        evidence: 0,
        unknown: 0,
        conflict: 0,
        missing: 0,
    };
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
            None => identity_exact_id(preview.identity().authority()),
        };
        let scope_decision = declaration_scope_decision(
            preview,
            scoped_input.input,
            scoped_input.cloudformation.as_ref(),
            cdk_scopes.as_ref(),
            *endpoint,
        );
        let duplicate_identity = duplicate_identities
            .get(declaration_index)
            .copied()
            .ok_or(ConfigComparisonError::CountOverflow)?;
        append_preview_comparisons(
            preview,
            *endpoint,
            scope_decision,
            declaration_index,
            source_id,
            duplicate_identity,
            captured_identity,
            properties,
            observations,
            index,
            catalog,
            &mut comparisons,
            &mut counts,
        )?;
    }
    let mut source_associations = Vec::new();
    source_associations
        .try_reserve_exact(comparisons.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
    for comparison in &mut comparisons {
        let association = Arc::new(DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::ProvenanceUnbound,
        });
        comparison.source_association = Arc::clone(&association);
        source_associations.push(association);
    }
    let source_associations = source_associations.into_boxed_slice();
    Ok(ConfigComparisonReport {
        comparisons: comparisons.into_boxed_slice(),
        source_associations,
        counts,
    })
}

#[allow(clippy::too_many_arguments)]
fn append_preview_comparisons<'a>(
    preview: &DeclaredConfigPreview,
    endpoint: Endpoint<'_>,
    scope_decision: DeploymentScopeDecision,
    declaration_index: usize,
    source_id: Option<&str>,
    duplicate_identity: bool,
    captured_identity: bool,
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
    comparisons: &mut Vec<PropertyComparison<'a>>,
    counts: &mut ConfigComparisonCounts,
) -> Result<(), ConfigComparisonError> {
    match resolve_preview_observation(
        preview,
        endpoint,
        scope_decision,
        source_id,
        captured_identity,
        duplicate_identity,
        observations,
    ) {
        PreviewObservation::Found(observation) => append_resolved_properties(
            preview,
            endpoint,
            declaration_index,
            properties,
            observation,
            index,
            catalog,
            comparisons,
            counts,
        ),
        PreviewObservation::Unknown(resource, reason) => append_unknown_properties(
            preview,
            declaration_index,
            properties,
            resource,
            reason,
            comparisons,
            counts,
        ),
    }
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
    let mut identities = Vec::new();
    identities
        .try_reserve_exact(previews.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
    for (index, (preview, endpoint)) in previews.iter().zip(endpoints).enumerate() {
        let resource_id = match capture {
            Some(capture) => captured_resource_id(Some(capture), preview.declaration_id()),
            None => identity_exact_id(preview.identity().authority()),
        };
        if let Some(resource_id) = resource_id {
            identities.push((*endpoint, resource_id, index));
        }
    }
    identities.sort_unstable_by(
        |(left_endpoint, left_id, _), (right_endpoint, right_id, _)| {
            left_endpoint
                .cmp(right_endpoint)
                .then_with(|| left_id.cmp(right_id))
        },
    );
    let mut duplicates = Vec::new();
    duplicates
        .try_reserve_exact(previews.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
    duplicates.resize(previews.len(), false);
    let mut start = 0usize;
    while start < identities.len() {
        let Some((endpoint, id, _)) = identities.get(start) else {
            break;
        };
        let mut end = start.saturating_add(1);
        while identities
            .get(end)
            .is_some_and(|(candidate, candidate_id, _)| candidate == endpoint && candidate_id == id)
        {
            end = end.saturating_add(1);
        }
        if end.saturating_sub(start) > 1 {
            for (_, _, index) in identities
                .get(start..end)
                .ok_or(ConfigComparisonError::CountOverflow)?
            {
                if let Some(duplicate) = duplicates.get_mut(*index) {
                    *duplicate = true;
                }
            }
        }
        start = end;
    }
    Ok(duplicates)
}

#[allow(clippy::too_many_arguments)]
fn append_resolved_properties<'a>(
    preview: &DeclaredConfigPreview,
    endpoint: Endpoint<'_>,
    declaration_index: usize,
    properties: &[&'a str],
    observation: &'a Observation,
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
    comparisons: &mut Vec<PropertyComparison<'a>>,
    counts: &mut ConfigComparisonCounts,
) -> Result<(), ConfigComparisonError> {
    for &property in properties {
        let comparison = compare_observation_property(
            preview.configuration(),
            endpoint,
            declaration_index,
            property,
            observation,
            index,
            catalog,
        )?;
        counts.include(&comparison)?;
        comparisons.push(comparison);
    }
    Ok(())
}
fn append_unknown_properties<'a>(
    preview: &DeclaredConfigPreview,
    declaration_index: usize,
    properties: &[&'a str],
    resource: Option<&'a ResourceKey>,
    reason: ComparisonUnknownReason,
    comparisons: &mut Vec<PropertyComparison<'a>>,
    counts: &mut ConfigComparisonCounts,
) -> Result<(), ConfigComparisonError> {
    for &property in properties {
        preview.configuration().property(property)?;
        let comparison = unknown_comparison(declaration_index, resource, property, reason.clone());
        counts.include(&comparison)?;
        comparisons.push(comparison);
    }
    Ok(())
}

fn identity_exact_id(authority: DeclaredIdentityAuthority<'_>) -> Option<&str> {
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
    preview: &DeclaredConfigPreview,
    declaration_endpoint: Endpoint<'_>,
    scope_decision: DeploymentScopeDecision,
    source_id: Option<&str>,
    captured_identity: bool,
    duplicate_identity: bool,
    observations: &'a [&'a Observation],
) -> PreviewObservation<'a> {
    match scope_decision {
        DeploymentScopeDecision::Unbound => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationScopeUnbound,
            );
        }
        DeploymentScopeDecision::Invalid => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationScopeInvalid,
            );
        }
        DeploymentScopeDecision::Mismatch => {
            return PreviewObservation::Unknown(
                None,
                ComparisonUnknownReason::DeclarationScopeMismatch,
            );
        }
        DeploymentScopeDecision::Matches => {}
    }
    let source_id = match (source_id, captured_identity, preview.identity().authority()) {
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
    if declaration_endpoint.id() != source_id {
        return PreviewObservation::Unknown(
            None,
            ComparisonUnknownReason::DeclarationIdentityMismatch,
        );
    }
    if duplicate_identity {
        return PreviewObservation::Unknown(
            None,
            ComparisonUnknownReason::DeclarationIdentityAmbiguous,
        );
    }
    let mut matching = observations
        .iter()
        .copied()
        .filter(|observation| observation_endpoint(observation) == Some(declaration_endpoint));
    let Some(observation) = matching.next() else {
        let reason = if observations
            .iter()
            .any(|observation| observation.key().id.as_str() == source_id)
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
    configuration: &DeclaredConfiguration,
    declaration_endpoint: Endpoint<'_>,
    declaration_index: usize,
    property: &'a str,
    observation: &'a Observation,
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<PropertyComparison<'a>, ConfigComparisonError> {
    let declared = configuration.property(property)?;
    let endpoint = observation_endpoint(observation);
    let identity_matches = endpoint.is_some_and(|endpoint| {
        decision::declaration_endpoint_admitted(declaration_endpoint == endpoint, true)
    });
    let scope_state = endpoint.map(|endpoint| index.neighborhood(endpoint).scope_state());
    let reference_state = endpoint.map(|endpoint| index.reference_state(endpoint));
    let reference_complete = reference_state == Some(ReferenceState::Complete);
    let scope_complete = scope_state == Some(ScopeState::Complete);
    let result = if !identity_matches {
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationIdentityMismatch)
    } else if !identity::resource_type_matches_kind(
        configuration.resource_type(),
        observation.key().kind.as_str(),
    ) {
        PropertyResult::Unknown(ComparisonUnknownReason::IncomparableType)
    } else if catalog_projection_protects_property(catalog, &observation.key().kind, property) {
        PropertyResult::Unknown(ComparisonUnknownReason::SensitiveValue)
    } else if !decision::indexed_evidence_admitted(reference_complete, scope_complete) {
        match (reference_state, scope_state) {
            (Some(ReferenceState::Ambiguous), _) => {
                PropertyResult::Unknown(ComparisonUnknownReason::AmbiguousReference)
            }
            (Some(ReferenceState::Unresolved), _) => {
                PropertyResult::Unknown(ComparisonUnknownReason::UnresolvedReference)
            }
            (_, Some(ScopeState::Missing)) => {
                PropertyResult::Unknown(ComparisonUnknownReason::ScopeEvidenceMissing)
            }
            (Some(ReferenceState::UnverifiedClaim), _) => {
                PropertyResult::Unknown(ComparisonUnknownReason::UnverifiedEvidence)
            }
            _ => PropertyResult::Unknown(ComparisonUnknownReason::IncompleteEvidence),
        }
    } else {
        match documented_path(catalog, observation.key().kind.as_str(), property) {
            None => PropertyResult::Unknown(ComparisonUnknownReason::UndocumentedProperty),
            Some((_, scalar)) if !schema_compatible(&declared, scalar) => {
                PropertyResult::Unknown(ComparisonUnknownReason::IncomparableType)
            }
            Some(_) if scope_state != Some(ScopeState::Complete) => {
                let reason = if scope_state == Some(ScopeState::Missing) {
                    ComparisonUnknownReason::ScopeEvidenceMissing
                } else {
                    ComparisonUnknownReason::IncompleteEvidence
                };
                PropertyResult::Unknown(reason)
            }
            Some((path, _)) => {
                let observed = lookup_property(observation.record().root(), path)?;
                value::compare_values(declared, observed, 0)?
            }
        }
    };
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
