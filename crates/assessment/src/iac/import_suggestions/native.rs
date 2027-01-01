use super::decision::{
    ImportDecision, ImportEvidenceFreshness, ImportIdentityEvidence, ImportOwnership,
    ImportProviderEvidence, decide_import_suggestion,
};
use super::{
    ImportPreview, ImportRejection, ImportSuggestionError, ValidatedTarget, build_suggestion,
    copy_string, valid_text,
};
use crate::evidence::edge::ScopeEvidence;
use crate::iac::adoption::{
    Adoption, DeclarationMatch, SourceCoverage, SourceEvidence, classify_resource,
};
use crate::iac::cdk_assembly::ArtifactFile;
use crate::iac::cdk_declarations::{AssemblyCoverage, extract_declarations};
use crate::iac::cloudformation_coverage::StackCoverage;
use crate::iac::cloudformation_matching::{
    CfnInventoryIndex, CfnKindMapping, DeclarationIdentity, MatchedCfnDeclaration,
    RelationshipEvidence, UnresolvedReason,
};
use crate::iac::cloudformation_stack::StackRecord;
use crate::iac::declared_config::DeclaredConfigSource;
use crate::iac::declared_config::preview::{
    DeclaredConfigPreview, DeclaredConfigPreviewInput, preview_declared_configurations,
};
use crate::iac::pulumi_ingest::{
    PulumiExportEvidence, PulumiImport, PulumiImportMatch, PulumiImportOutcome,
    ingest_pulumi_export,
};
use crate::iac::pulumi_matching::{PulumiProviderScope, PulumiUnresolvedReason};
use crate::iac::terraform_coverage::{StateFileEvidence, TerraformCoverage, classify_state_source};
use crate::iac::terraform_state::TfMode;
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use inventory_core::inventory::{Kind, ResourceKey, ScopeOutcome};

const MAX_NATIVE_MAPPINGS: usize = 64;
const MAX_NATIVE_ID_BYTES: usize = 1024;
const MAX_TARGET_BYTES: usize = 4096;
const MAX_PULUMI_NAME_BYTES: usize = 1024;

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct NativeKindMapping {
        resource_type: String => borrow &str,
        kind: Kind => borrow &Kind,
    }
}

impl NativeKindMapping {
    pub fn new(resource_type: &str, kind: Kind) -> Result<Self, ImportSuggestionError> {
        if !valid_text(resource_type, 512) {
            return Err(ImportSuggestionError::InvalidNativeEvidence);
        }
        Ok(Self {
            resource_type: copy_string(resource_type)?,
            kind,
        })
    }
}

#[derive(Clone, Copy)]
pub enum NativeImportEvidence<'a> {
    CloudFormation {
        stack: &'a StackRecord,
        template: &'a [u8],
        mappings: &'a [CfnKindMapping],
        coverage: &'a StackCoverage<'a>,
        scopes: &'a [ScopeEvidence<'a, 'a>],
    },
    Cdk {
        stack: &'a StackRecord,
        manifest: &'a [u8],
        files: &'a [ArtifactFile<'a>],
        artifact_id: &'a str,
        mappings: &'a [CfnKindMapping],
        coverage: &'a StackCoverage<'a>,
        scopes: &'a [ScopeEvidence<'a, 'a>],
    },
    Terraform {
        state: StateFileEvidence<'a>,
        mappings: &'a [NativeKindMapping],
        scopes: &'a [ScopeEvidence<'a, 'a>],
    },
    OpenTofu {
        state: StateFileEvidence<'a>,
        mappings: &'a [NativeKindMapping],
        scopes: &'a [ScopeEvidence<'a, 'a>],
    },
    Pulumi {
        evidence: PulumiExportEvidence<'a, 'a>,
        provider_scopes: &'a [PulumiProviderScope<'a>],
    },
}

#[derive(Clone, Debug)]
enum OwnedTarget {
    Declaration(String),
    Address(String),
    Pulumi { resource_type: String, name: String },
}

#[derive(Clone, Debug)]
struct TargetAssessment {
    identity: ImportIdentityEvidence,
    provider: ImportProviderEvidence,
    format_supported: bool,
    relationship_verified: bool,
    target: Option<OwnedTarget>,
    native_id: Option<String>,
}

impl TargetAssessment {
    fn new(format: DeclaredConfigSource) -> Self {
        Self {
            identity: ImportIdentityEvidence::Missing,
            provider: ImportProviderEvidence::Unverified,
            format_supported: supported_format(format),
            relationship_verified: false,
            target: None,
            native_id: None,
        }
    }

    fn exact(format: DeclaredConfigSource, target: OwnedTarget, native_id: String) -> Self {
        Self {
            identity: ImportIdentityEvidence::UniqueExact,
            provider: ImportProviderEvidence::Supported,
            format_supported: supported_format(format),
            relationship_verified: true,
            target: Some(target),
            native_id: Some(native_id),
        }
    }

    fn validated_target(&self, format: DeclaredConfigSource) -> Option<ValidatedTarget<'_>> {
        let native_id = self.native_id.as_deref()?;
        if !valid_text(native_id, MAX_NATIVE_ID_BYTES) {
            return None;
        }
        match (&self.target, format) {
            (
                Some(OwnedTarget::Declaration(value)),
                DeclaredConfigSource::CloudFormation | DeclaredConfigSource::Cdk,
            ) if valid_text(value, MAX_TARGET_BYTES) => Some(ValidatedTarget::Identifier(value)),
            (Some(OwnedTarget::Address(address)), DeclaredConfigSource::Terraform)
                if valid_text(address, MAX_TARGET_BYTES) =>
            {
                Some(ValidatedTarget::Terraform {
                    program: "terraform",
                    address,
                })
            }
            (Some(OwnedTarget::Address(address)), DeclaredConfigSource::OpenTofu)
                if valid_text(address, MAX_TARGET_BYTES) =>
            {
                Some(ValidatedTarget::Terraform {
                    program: "tofu",
                    address,
                })
            }
            (
                Some(OwnedTarget::Pulumi {
                    resource_type,
                    name,
                }),
                DeclaredConfigSource::PulumiCustom,
            ) if valid_text(resource_type, MAX_TARGET_BYTES)
                && valid_text(name, MAX_PULUMI_NAME_BYTES) =>
            {
                Some(ValidatedTarget::Pulumi {
                    resource_type,
                    name,
                })
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct OwnershipScan {
    exact: bool,
    ambiguous: bool,
    unverified: bool,
}

impl OwnershipScan {
    fn offer(&mut self, declaration_match: DeclarationMatch) {
        match declaration_match {
            DeclarationMatch::Exact => self.exact = true,
            DeclarationMatch::Ambiguous => self.ambiguous = true,
            DeclarationMatch::Unverified => self.unverified = true,
            DeclarationMatch::None => {}
        }
    }

    fn finish(self) -> DeclarationMatch {
        if self.ambiguous {
            DeclarationMatch::Ambiguous
        } else if self.unverified {
            DeclarationMatch::Unverified
        } else if self.exact {
            DeclarationMatch::Exact
        } else {
            DeclarationMatch::None
        }
    }
}

#[derive(Debug)]
struct TargetScan {
    exact: usize,
    adverse: Option<ImportIdentityEvidence>,
    candidate: Option<TargetAssessment>,
}

impl TargetScan {
    fn new() -> Self {
        Self {
            exact: 0,
            adverse: None,
            candidate: None,
        }
    }

    fn offer_exact(&mut self, candidate: TargetAssessment) {
        self.exact = self.exact.saturating_add(1);
        if self.exact == 1 {
            self.candidate = Some(candidate);
        }
    }

    fn offer_adverse(&mut self, identity: ImportIdentityEvidence) {
        if self
            .adverse
            .is_none_or(|current| identity_rank(identity) > identity_rank(current))
        {
            self.adverse = Some(identity);
        }
    }

    fn finish(self, format: DeclaredConfigSource) -> Option<TargetAssessment> {
        if self.exact == 1 && self.adverse.is_none() {
            return self
                .candidate
                .filter(|candidate| candidate.identity == ImportIdentityEvidence::UniqueExact);
        }
        let mut result = TargetAssessment::new(format);
        result.identity = if self.exact > 1 {
            ImportIdentityEvidence::Ambiguous
        } else {
            self.adverse.unwrap_or(ImportIdentityEvidence::Missing)
        };
        Some(result)
    }
}

fn identity_rank(identity: ImportIdentityEvidence) -> u8 {
    match identity {
        ImportIdentityEvidence::Missing => 1,
        ImportIdentityEvidence::Unverified => 2,
        ImportIdentityEvidence::Unsupported => 3,
        ImportIdentityEvidence::Ambiguous => 4,
        ImportIdentityEvidence::UniqueExact => 5,
    }
}

struct NodeAssessment {
    ownership: DeclarationMatch,
    target: TargetAssessment,
}

struct NativeAssessment {
    format: DeclaredConfigSource,
    coverage: SourceCoverage,
    nodes: Vec<NodeAssessment>,
}

pub fn preview_import_suggestions<'a>(
    graph: &CanonicalGraph<'a>,
    current: NativeImportEvidence<'a>,
    target: NativeImportEvidence<'a>,
) -> Result<Box<[ImportPreview]>, ImportSuggestionError> {
    let resolved_current = assess_native(graph, &current)?;
    let resolved_target = assess_native(graph, &target)?;
    if resolved_current.format != resolved_target.format {
        return Err(ImportSuggestionError::MismatchedNativeFormats);
    }
    let mut output =
        crate::try_vec_exact(graph.nodes().len(), ImportSuggestionError::AllocationFailed)?;
    for (index, key) in graph.nodes().iter().enumerate() {
        let current_node = resolved_current
            .nodes
            .get(index)
            .ok_or(ImportSuggestionError::InvalidNativeEvidence)?;
        let target_node = resolved_target
            .nodes
            .get(index)
            .ok_or(ImportSuggestionError::InvalidNativeEvidence)?;
        let adoption = classify_resource(&[SourceEvidence {
            coverage: resolved_current.coverage,
            declaration_match: current_node.ownership,
        }]);
        let ownership = match adoption {
            Adoption::Unmanaged => ImportOwnership::Unmanaged,
            Adoption::Adopted => ImportOwnership::Adopted,
            Adoption::Unknown => ImportOwnership::Unknown,
        };
        let freshness = if resolved_current.coverage == SourceCoverage::Complete
            && resolved_target.coverage == SourceCoverage::Complete
        {
            ImportEvidenceFreshness::Current
        } else {
            ImportEvidenceFreshness::Stale
        };
        let native_id = target_node
            .target
            .native_id
            .as_deref()
            .unwrap_or(key.id.as_str());
        let decision = decide_import_suggestion(
            native_id,
            target_node.target.format_supported,
            target_node.target.provider,
            target_node.target.identity,
            freshness,
            target_node.target.relationship_verified,
            ownership,
        );
        let preview = match decision {
            ImportDecision::Rejected(reason) => ImportPreview::Rejected(reason),
            ImportDecision::Suggested(identity) => {
                if !valid_text(identity, MAX_NATIVE_ID_BYTES) {
                    ImportPreview::Rejected(ImportRejection::InvalidStableIdentity)
                } else if let Some(native_target) =
                    target_node.target.validated_target(resolved_target.format)
                {
                    build_suggestion(resolved_target.format, native_target, identity)
                        .map(ImportPreview::Suggested)?
                } else {
                    ImportPreview::Rejected(ImportRejection::InvalidTarget)
                }
            }
        };
        output.push(preview);
    }
    Ok(output.into_boxed_slice())
}

fn assess_template<'a>(
    graph: &CanonicalGraph<'a>,
    stack: &StackRecord,
    template: &[u8],
    mappings: &[CfnKindMapping],
    context: (&StackCoverage<'a>, &[ScopeEvidence<'a, 'a>]),
) -> Result<NativeAssessment, ImportSuggestionError> {
    let (coverage, scopes) = context;
    let index = CfnInventoryIndex::build(graph, scopes)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let matched = index
        .match_template(stack, template, mappings)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(template))
            .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    assess_cloudformation(
        graph,
        (
            DeclaredConfigSource::CloudFormation,
            SourceCoverage::from_cloudformation(coverage),
        ),
        &matched.declarations,
        &previews,
        None,
    )
}

fn assess_cdk<'a>(
    graph: &CanonicalGraph<'a>,
    stack: &StackRecord,
    artifact: &(&[u8], &[ArtifactFile<'a>], &str),
    mappings: &[CfnKindMapping],
    context: (&StackCoverage<'a>, &[ScopeEvidence<'a, 'a>]),
) -> Result<NativeAssessment, ImportSuggestionError> {
    let (coverage, scopes) = context;
    let (manifest, files, artifact_id) = *artifact;
    let assembly = extract_declarations(manifest, files)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let index = CfnInventoryIndex::build(graph, scopes)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let matched = index
        .match_cdk_declarations(stack, &assembly, artifact_id, mappings)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk { manifest, files })
            .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let mut source_coverage = SourceCoverage::from_cloudformation(coverage);
    if assembly.coverage() == AssemblyCoverage::Partial
        && source_coverage == SourceCoverage::Complete
    {
        source_coverage = SourceCoverage::Partial;
    }
    assess_cloudformation(
        graph,
        (DeclaredConfigSource::Cdk, source_coverage),
        &matched,
        &previews,
        Some(artifact_id),
    )
}

fn assess_native<'a>(
    graph: &CanonicalGraph<'a>,
    input: &NativeImportEvidence<'a>,
) -> Result<NativeAssessment, ImportSuggestionError> {
    match input {
        NativeImportEvidence::CloudFormation {
            stack,
            template,
            mappings,
            coverage,
            scopes,
        } => assess_template(graph, stack, template, mappings, (coverage, scopes)),
        NativeImportEvidence::Cdk {
            stack,
            manifest,
            files,
            artifact_id,
            mappings,
            coverage,
            scopes,
        } => assess_cdk(
            graph,
            stack,
            &(*manifest, *files, *artifact_id),
            mappings,
            (coverage, scopes),
        ),
        NativeImportEvidence::Terraform {
            state,
            mappings,
            scopes,
        } => assess_terraform(
            graph,
            DeclaredConfigSource::Terraform,
            state,
            mappings,
            scopes,
        ),
        NativeImportEvidence::OpenTofu {
            state,
            mappings,
            scopes,
        } => assess_terraform(
            graph,
            DeclaredConfigSource::OpenTofu,
            state,
            mappings,
            scopes,
        ),
        NativeImportEvidence::Pulumi {
            evidence,
            provider_scopes,
        } => assess_pulumi(graph, evidence, provider_scopes),
    }
}

fn assess_cloudformation(
    graph: &CanonicalGraph<'_>,
    source: (DeclaredConfigSource, SourceCoverage),
    declarations: &[MatchedCfnDeclaration],
    previews: &[DeclaredConfigPreview],
    artifact_id: Option<&str>,
) -> Result<NativeAssessment, ImportSuggestionError> {
    let (format, coverage) = source;
    let mut nodes =
        crate::try_vec_exact(graph.nodes().len(), ImportSuggestionError::AllocationFailed)?;
    for key in graph.nodes() {
        nodes.push(assess_cfn_node(
            key,
            format,
            declarations,
            previews,
            artifact_id,
        )?);
    }
    Ok(NativeAssessment {
        format,
        coverage,
        nodes,
    })
}

fn assess_cfn_node(
    key: &ResourceKey,
    format: DeclaredConfigSource,
    declarations: &[MatchedCfnDeclaration],
    previews: &[DeclaredConfigPreview],
    artifact_id: Option<&str>,
) -> Result<NodeAssessment, ImportSuggestionError> {
    let mut ownership = OwnershipScan::default();
    let mut target = TargetScan::new();
    for matched in declarations {
        let declaration = &matched.declaration;
        let id_matches = declaration
            .physical_id
            .as_ref()
            .is_some_and(|id| id.as_str() == key.id.as_str());
        match &matched.identity {
            DeclarationIdentity::Linked(linked) if linked == key => {
                if matched.relationship != RelationshipEvidence::Verified {
                    ownership.offer(DeclarationMatch::Unverified);
                    target.offer_adverse(ImportIdentityEvidence::Unverified);
                    continue;
                }
                let native_id = declaration
                    .physical_id
                    .as_ref()
                    .filter(|_| id_matches)
                    .ok_or(ImportSuggestionError::InvalidNativeEvidence)?;
                ownership.offer(DeclarationMatch::Exact);
                let preview_matches = preview_match_count(
                    previews,
                    format,
                    declaration.logical_id.as_str(),
                    artifact_id,
                );
                let target_name = match artifact_id {
                    Some(artifact) => join_declaration(artifact, declaration.logical_id.as_str())?,
                    None => copy_string(declaration.logical_id.as_str())?,
                };
                let mut candidate = TargetAssessment::exact(
                    format,
                    OwnedTarget::Declaration(target_name),
                    copy_string(native_id.as_str())?,
                );
                candidate.format_supported = preview_matches == 1
                    && preview_source_matches(
                        previews,
                        format,
                        declaration.logical_id.as_str(),
                        artifact_id,
                    );
                target.offer_exact(candidate);
            }
            DeclarationIdentity::Linked(_) => {}
            DeclarationIdentity::Unresolved(_) if id_matches => {
                ownership.offer(DeclarationMatch::from_declaration_identity(
                    &matched.identity,
                ));
                target.offer_adverse(cfn_target_identity(&matched.identity));
            }
            DeclarationIdentity::Unresolved(_) => {}
        }
    }
    Ok(NodeAssessment {
        ownership: ownership.finish(),
        target: target
            .finish(format)
            .ok_or(ImportSuggestionError::InvalidNativeEvidence)?,
    })
}

fn join_declaration(left: &str, right: &str) -> Result<String, ImportSuggestionError> {
    let length = left
        .len()
        .checked_add(1)
        .and_then(|length| length.checked_add(right.len()))
        .ok_or(ImportSuggestionError::InvalidNativeEvidence)?;
    let mut output = String::new();
    output
        .try_reserve_exact(length)
        .map_err(|_| ImportSuggestionError::AllocationFailed)?;
    output.push_str(left);
    output.push('/');
    output.push_str(right);
    Ok(output)
}

fn preview_match_count(
    previews: &[DeclaredConfigPreview],
    format: DeclaredConfigSource,
    logical_id: &str,
    artifact_id: Option<&str>,
) -> usize {
    previews
        .iter()
        .filter(|preview| preview_source_id(preview, format, logical_id, artifact_id).is_some())
        .count()
}

fn preview_source_matches(
    previews: &[DeclaredConfigPreview],
    format: DeclaredConfigSource,
    logical_id: &str,
    artifact_id: Option<&str>,
) -> bool {
    previews.iter().any(|preview| {
        preview.source() == format
            && preview_source_id(preview, format, logical_id, artifact_id).is_some()
    })
}

fn preview_source_id<'a>(
    preview: &'a DeclaredConfigPreview,
    format: DeclaredConfigSource,
    logical_id: &str,
    artifact_id: Option<&str>,
) -> Option<&'a str> {
    let id = preview.declaration_id();
    match (format, artifact_id) {
        (DeclaredConfigSource::CloudFormation, None) if id == logical_id => Some(id),
        (DeclaredConfigSource::Cdk, Some(artifact)) => id
            .strip_prefix(artifact)
            .and_then(|rest| rest.strip_prefix('/'))
            .filter(|rest| *rest == logical_id)
            .map(|_| id),
        _ => None,
    }
}

fn cfn_target_identity(identity: &DeclarationIdentity) -> ImportIdentityEvidence {
    match identity {
        DeclarationIdentity::Linked(_) => ImportIdentityEvidence::UniqueExact,
        DeclarationIdentity::Unresolved(
            UnresolvedReason::Ambiguous { .. } | UnresolvedReason::AmbiguousTypeMapping,
        ) => ImportIdentityEvidence::Ambiguous,
        DeclarationIdentity::Unresolved(UnresolvedReason::UnsupportedResourceType) => {
            ImportIdentityEvidence::Unsupported
        }
        DeclarationIdentity::Unresolved(
            UnresolvedReason::MissingPhysicalId | UnresolvedReason::NoExactIdentity,
        ) => ImportIdentityEvidence::Missing,
        DeclarationIdentity::Unresolved(_) => ImportIdentityEvidence::Unverified,
    }
}

fn assess_pulumi<'a>(
    graph: &CanonicalGraph<'a>,
    evidence: &PulumiExportEvidence<'a, 'a>,
    provider_scopes: &[PulumiProviderScope<'a>],
) -> Result<NativeAssessment, ImportSuggestionError> {
    let artifact = match evidence {
        PulumiExportEvidence::Supplied(artifact) => Some(artifact),
        PulumiExportEvidence::NotSupplied | PulumiExportEvidence::ReadFailed => None,
    };
    let outcome = ingest_pulumi_export(*evidence, graph, provider_scopes);
    let coverage = source_coverage(outcome.coverage());
    let previews = match artifact {
        Some(present_artifact) => preview_declared_configurations(
            DeclaredConfigPreviewInput::Pulumi(present_artifact.file.bytes),
        )
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?,
        None => Vec::new().into_boxed_slice(),
    };
    let import = match &outcome {
        PulumiImportOutcome::Complete(import) | PulumiImportOutcome::Partial(import) => {
            Some(import)
        }
        PulumiImportOutcome::Unobserved | PulumiImportOutcome::Failed(_) => None,
    };
    let mut nodes =
        crate::try_vec_exact(graph.nodes().len(), ImportSuggestionError::AllocationFailed)?;
    for key in graph.nodes() {
        let mut ownership = OwnershipScan::default();
        let mut target = TargetScan::new();
        if let Some(present_import) = import {
            for matched in present_import.matches() {
                assess_pulumi_match(
                    present_import,
                    matched,
                    key,
                    &(provider_scopes, previews.as_ref()),
                    (&mut ownership, &mut target),
                )?;
            }
        }
        nodes.push(NodeAssessment {
            ownership: ownership.finish(),
            target: target
                .finish(DeclaredConfigSource::PulumiCustom)
                .ok_or(ImportSuggestionError::InvalidNativeEvidence)?,
        });
    }
    Ok(NativeAssessment {
        format: DeclaredConfigSource::PulumiCustom,
        coverage,
        nodes,
    })
}

fn pulumi_link<'a>(matched: &PulumiImportMatch<'a>) -> (usize, Option<&'a ResourceKey>) {
    match matched {
        PulumiImportMatch::Linked {
            declaration_index,
            inventory_resource,
            ..
        } => (*declaration_index, Some(*inventory_resource)),
        PulumiImportMatch::Unresolved {
            declaration_index, ..
        }
        | PulumiImportMatch::NonCloud {
            declaration_index, ..
        } => (*declaration_index, None),
    }
}

fn assess_pulumi_match(
    import: &PulumiImport<'_, '_, '_>,
    matched: &PulumiImportMatch<'_>,
    key: &ResourceKey,
    context: &(&[PulumiProviderScope<'_>], &[DeclaredConfigPreview]),
    scans: (&mut OwnershipScan, &mut TargetScan),
) -> Result<(), ImportSuggestionError> {
    let (provider_scopes, previews) = *context;
    let (ownership, target) = scans;
    let (declaration_index, linked) = pulumi_link(matched);
    let Some(declaration) = import.declaration(declaration_index) else {
        return Err(ImportSuggestionError::InvalidNativeEvidence);
    };
    let id_matches = declaration.id() == Some(key.id.as_str());
    if let Some(present_linked) = linked {
        if present_linked != key {
            return Ok(());
        }
        if !id_matches {
            return Err(ImportSuggestionError::InvalidNativeEvidence);
        }
        ownership.offer(DeclarationMatch::Exact);
        return offer_linked_pulumi(declaration, key, provider_scopes, previews, target);
    }
    if !id_matches {
        return Ok(());
    }
    match matched {
        PulumiImportMatch::Linked { .. } => {}
        PulumiImportMatch::NonCloud { .. } => {
            ownership.offer(DeclarationMatch::Unverified);
            target.offer_adverse(ImportIdentityEvidence::Unsupported);
        }
        PulumiImportMatch::Unresolved { reason, .. } => {
            let (claim, identity) = unresolved_pulumi_evidence(*reason);
            ownership.offer(claim);
            target.offer_adverse(identity);
        }
    }
    Ok(())
}

fn unresolved_pulumi_evidence(
    reason: PulumiUnresolvedReason,
) -> (DeclarationMatch, ImportIdentityEvidence) {
    match reason {
        PulumiUnresolvedReason::AmbiguousProviderScope
        | PulumiUnresolvedReason::AmbiguousInventoryIdentity => (
            DeclarationMatch::Ambiguous,
            ImportIdentityEvidence::Ambiguous,
        ),
        PulumiUnresolvedReason::UnknownId | PulumiUnresolvedReason::MissingId => {
            (DeclarationMatch::None, ImportIdentityEvidence::Missing)
        }
        PulumiUnresolvedReason::UnsupportedResourceType | PulumiUnresolvedReason::TypeMismatch => (
            DeclarationMatch::Unverified,
            ImportIdentityEvidence::Unsupported,
        ),
        PulumiUnresolvedReason::MissingProvider
        | PulumiUnresolvedReason::MissingProviderScope
        | PulumiUnresolvedReason::UnverifiedEvidence
        | PulumiUnresolvedReason::IncompleteInventory => (
            DeclarationMatch::Unverified,
            ImportIdentityEvidence::Unverified,
        ),
    }
}

fn offer_linked_pulumi(
    declaration: &crate::iac::pulumi_export::PulumiResource,
    key: &ResourceKey,
    provider_scopes: &[PulumiProviderScope<'_>],
    previews: &[DeclaredConfigPreview],
    target: &mut TargetScan,
) -> Result<(), ImportSuggestionError> {
    let provider_count = declaration.provider().map_or(0, |provider| {
        provider_scopes
            .iter()
            .filter(|scope| {
                scope.provider == provider
                    && scope.account == &key.account
                    && scope.region == &key.region
            })
            .count()
    });
    if provider_count != 1 {
        target.offer_adverse(ImportIdentityEvidence::Unverified);
        return Ok(());
    }
    let preview_count = previews
        .iter()
        .filter(|preview| preview.declaration_id() == declaration.urn().as_str())
        .count();
    let custom_preview = previews.iter().any(|preview| {
        preview.declaration_id() == declaration.urn().as_str()
            && preview.source() == DeclaredConfigSource::PulumiCustom
    });
    let name = declaration
        .urn()
        .as_str()
        .rsplit("::")
        .next()
        .ok_or(ImportSuggestionError::InvalidNativeEvidence)?;
    let mut candidate = TargetAssessment::exact(
        DeclaredConfigSource::PulumiCustom,
        OwnedTarget::Pulumi {
            resource_type: copy_string(declaration.resource_type())?,
            name: copy_string(name)?,
        },
        copy_string(key.id.as_str())?,
    );
    candidate.format_supported = preview_count == 1 && custom_preview;
    target.offer_exact(candidate);
    Ok(())
}

fn assess_terraform<'a>(
    graph: &CanonicalGraph<'a>,
    format: DeclaredConfigSource,
    state: &StateFileEvidence<'a>,
    mappings: &[NativeKindMapping],
    scopes: &[ScopeEvidence<'a, 'a>],
) -> Result<NativeAssessment, ImportSuggestionError> {
    if mappings.len() > MAX_NATIVE_MAPPINGS {
        return Err(ImportSuggestionError::InvalidNativeEvidence);
    }
    let outcome = classify_state_source(*state);
    let coverage = SourceCoverage::from_terraform(&outcome);
    let resources = match &outcome {
        TerraformCoverage::Complete(capture) => capture.state().resources(),
        TerraformCoverage::Unobserved(_) | TerraformCoverage::Failed(_) => &[],
    };
    let previews = terraform_previews(format, state)?;
    let index = CfnInventoryIndex::build(graph, scopes)
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?;
    let mut nodes =
        crate::try_vec_exact(graph.nodes().len(), ImportSuggestionError::AllocationFailed)?;
    for key in graph.nodes() {
        let mut ownership = OwnershipScan::default();
        let mut target = TargetScan::new();
        for resource in resources {
            let Some(native_id) = managed_id(resource, key) else {
                continue;
            };
            let mapping = native_mapping(mappings, resource.resource_type(), key);
            if let Some((claim, identity)) = mapping.adverse_evidence(|| {
                graph.coverage() == SnapshotCoverage::Complete
                    && index.has_verified_target_relationship(key)
            }) {
                ownership.offer(claim);
                target.offer_adverse(identity);
                continue;
            }
            ownership.offer(DeclarationMatch::Exact);
            let candidate = terraform_candidate(format, resource, native_id, &previews)?;
            target.offer_exact(candidate);
        }
        nodes.push(NodeAssessment {
            ownership: ownership.finish(),
            target: target
                .finish(format)
                .ok_or(ImportSuggestionError::InvalidNativeEvidence)?,
        });
    }
    Ok(NativeAssessment {
        format,
        coverage,
        nodes,
    })
}

fn terraform_previews(
    format: DeclaredConfigSource,
    state: &StateFileEvidence<'_>,
) -> Result<Box<[DeclaredConfigPreview]>, ImportSuggestionError> {
    let bytes = match state {
        StateFileEvidence::Readable(bytes) => Some(bytes),
        StateFileEvidence::NotSupplied
        | StateFileEvidence::Absent
        | StateFileEvidence::Unreadable => None,
    };
    Ok(match bytes {
        Some(present_bytes) => preview_declared_configurations(match format {
            DeclaredConfigSource::Terraform => DeclaredConfigPreviewInput::Terraform(present_bytes),
            DeclaredConfigSource::OpenTofu => DeclaredConfigPreviewInput::OpenTofu(present_bytes),
            DeclaredConfigSource::CloudFormation
            | DeclaredConfigSource::Cdk
            | DeclaredConfigSource::Pulumi
            | DeclaredConfigSource::PulumiCustom
            | DeclaredConfigSource::PulumiComponent => {
                return Err(ImportSuggestionError::InvalidNativeEvidence);
            }
        })
        .map_err(|_| ImportSuggestionError::InvalidNativeEvidence)?,
        None => Vec::new().into_boxed_slice(),
    })
}

fn terraform_candidate(
    format: DeclaredConfigSource,
    resource: &crate::iac::terraform_state::TfResource,
    native_id: &str,
    previews: &[DeclaredConfigPreview],
) -> Result<TargetAssessment, ImportSuggestionError> {
    let preview_count = previews
        .iter()
        .filter(|preview| preview.declaration_id() == resource.address().as_str())
        .count();
    let source_matches = previews.iter().any(|preview| {
        preview.declaration_id() == resource.address().as_str() && preview.source() == format
    });
    let mut candidate = TargetAssessment::exact(
        format,
        OwnedTarget::Address(copy_string(resource.address().as_str())?),
        copy_string(native_id)?,
    );
    candidate.provider = if terraform_provider_supported(format, resource.provider().as_str()) {
        ImportProviderEvidence::Supported
    } else {
        ImportProviderEvidence::Unsupported
    };
    candidate.format_supported = preview_count == 1 && source_matches;
    Ok(candidate)
}

#[derive(Clone, Copy)]
enum NativeMapping {
    One,
    Ambiguous,
    Unsupported,
}

impl NativeMapping {
    fn adverse_evidence(
        self,
        verified: impl FnOnce() -> bool,
    ) -> Option<(DeclarationMatch, ImportIdentityEvidence)> {
        match self {
            Self::Ambiguous => Some((
                DeclarationMatch::Ambiguous,
                ImportIdentityEvidence::Ambiguous,
            )),
            Self::Unsupported => Some((
                DeclarationMatch::Unverified,
                ImportIdentityEvidence::Unsupported,
            )),
            Self::One if verified() => None,
            Self::One => Some((
                DeclarationMatch::Unverified,
                ImportIdentityEvidence::Unverified,
            )),
        }
    }
}

fn managed_id<'a>(
    resource: &'a crate::iac::terraform_state::TfResource,
    key: &ResourceKey,
) -> Option<&'a str> {
    let id = resource.id()?.as_str();
    (resource.mode() == TfMode::Managed && resource.deposed().is_none() && id == key.id.as_str())
        .then_some(id)
}

fn native_mapping(
    mappings: &[NativeKindMapping],
    resource_type: &str,
    key: &ResourceKey,
) -> NativeMapping {
    let mut selected: Option<&Kind> = None;
    for mapping in mappings
        .iter()
        .filter(|mapping| mapping.resource_type() == resource_type)
    {
        if selected.is_some_and(|kind| kind != mapping.kind()) {
            return NativeMapping::Ambiguous;
        }
        selected = Some(mapping.kind());
    }
    match selected {
        Some(kind) if kind == &key.kind => NativeMapping::One,
        Some(_) | None => NativeMapping::Unsupported,
    }
}

fn terraform_provider_supported(format: DeclaredConfigSource, provider: &str) -> bool {
    match format {
        DeclaredConfigSource::Terraform => provider == "registry.terraform.io/hashicorp/aws",
        DeclaredConfigSource::OpenTofu => provider == "registry.opentofu.org/hashicorp/aws",
        DeclaredConfigSource::CloudFormation
        | DeclaredConfigSource::Cdk
        | DeclaredConfigSource::Pulumi
        | DeclaredConfigSource::PulumiCustom
        | DeclaredConfigSource::PulumiComponent => false,
    }
}

fn source_coverage(outcome: ScopeOutcome) -> SourceCoverage {
    match outcome {
        ScopeOutcome::Complete => SourceCoverage::Complete,
        ScopeOutcome::Partial => SourceCoverage::Partial,
        ScopeOutcome::Unobserved => SourceCoverage::Unobserved,
        ScopeOutcome::Inaccessible | ScopeOutcome::Unsupported | ScopeOutcome::Failed => {
            SourceCoverage::Failed
        }
    }
}

fn supported_format(format: DeclaredConfigSource) -> bool {
    matches!(
        format,
        DeclaredConfigSource::CloudFormation
            | DeclaredConfigSource::Cdk
            | DeclaredConfigSource::Terraform
            | DeclaredConfigSource::OpenTofu
            | DeclaredConfigSource::PulumiCustom
    )
}
