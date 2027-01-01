use self::decision::{classify_delivery, has_complete_coverage, publishes_export};
use super::cdk_assembly::ArtifactFile;
use super::git_source::{
    ProvenanceError, SourceKey, SourceKind, SourceProvenance, parse_source_provenance,
};
use super::pulumi_export::{PulumiError, PulumiResource};
use super::pulumi_matching::{
    MatchVisitError, PulumiMatchError, PulumiProviderScope, PulumiResourceMatch,
    PulumiUnresolvedReason, try_visit_pulumi_matches,
};
use super::source_association::{
    DeclarationAssociation, ParsedPulumiArtifact, visit_parsed_pulumi_associations,
};
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use crate::snapshot::s05::EvidenceEdge;
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use thiserror::Error;

mod decision;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub struct PulumiArtifactEvidence<'artifact, 'source> {
    pub file: ArtifactFile<'artifact>,
    pub source: SourceKey<'artifact>,
    pub provenance: Option<&'source SourceProvenance<'source>>,
}

impl core::fmt::Debug for PulumiArtifactEvidence<'_, '_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("PulumiArtifactEvidence")
            .field("file", &self.file.path)
            .field("source", &self.source)
            .field("provenance", &self.provenance)
            .finish()
    }
}

#[derive(Clone, Copy)]
pub enum PulumiExportEvidence<'artifact, 'source> {
    NotSupplied,
    ReadFailed,
    Supplied(PulumiArtifactEvidence<'artifact, 'source>),
}

impl core::fmt::Debug for PulumiExportEvidence<'_, '_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotSupplied => formatter.write_str("NotSupplied"),
            Self::ReadFailed => formatter.write_str("ReadFailed"),
            Self::Supplied(evidence) => formatter.debug_tuple("Supplied").field(evidence).finish(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum PulumiIngestError {
    #[error("Pulumi export artifact could not be read")]
    ReadFailed,
    #[error("Pulumi artifact path does not match its source identity")]
    ArtifactIdentityMismatch,
    #[error("Pulumi artifact source identity is invalid: {0}")]
    InvalidSource(ProvenanceError),
    #[error(transparent)]
    Export(PulumiError),
    #[error(transparent)]
    Matching(PulumiMatchError),
    #[error("Pulumi matcher returned declarations outside the parsed artifact")]
    ProjectionMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PulumiImportMatch<'inventory> {
    Linked {
        declaration_index: usize,
        inventory_resource: &'inventory ResourceKey,
        evidence: EvidenceEdge<'inventory>,
    },
    Unresolved {
        declaration_index: usize,
        reason: PulumiUnresolvedReason,
    },
    NonCloud {
        declaration_index: usize,
    },
}

record! {
    #[derive(Debug, PartialEq, Eq)]
    pub struct PulumiImport<'artifact, 'source, 'inventory> {
        parsed: ParsedPulumiArtifact<'artifact, 'source>,
        matches: Vec<PulumiImportMatch<'inventory>> => borrow &[PulumiImportMatch<'inventory>],
        coverage: ScopeOutcome => value,
    }
}

impl<'artifact, 'source, 'inventory> PulumiImport<'artifact, 'source, 'inventory> {
    #[must_use]
    pub fn export(&self) -> &super::pulumi_export::PulumiExport {
        self.parsed.export()
    }

    #[must_use]
    pub fn artifact_file(&self) -> ArtifactFile<'artifact> {
        self.parsed.artifact_file()
    }

    #[must_use]
    pub fn source(&self) -> SourceKey<'artifact> {
        self.parsed.source()
    }

    #[must_use]
    pub fn declaration(&self, index: usize) -> Option<&PulumiResource> {
        self.export().resources().get(index)
    }

    pub fn visit_source_associations(
        &self,
        visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, PulumiResource>),
    ) {
        visit_parsed_pulumi_associations(&self.parsed, visit);
    }

    #[must_use]
    pub fn provenance(&self) -> Option<&'source SourceProvenance<'source>> {
        self.parsed.provenance()
    }
}

#[derive(PartialEq, Eq)]
pub enum PulumiImportOutcome<'artifact, 'source, 'inventory> {
    Unobserved,
    Failed(PulumiIngestError),
    Partial(PulumiImport<'artifact, 'source, 'inventory>),
    Complete(PulumiImport<'artifact, 'source, 'inventory>),
}

impl PulumiImportOutcome<'_, '_, '_> {
    #[must_use]
    pub fn coverage(&self) -> ScopeOutcome {
        match self {
            Self::Unobserved => ScopeOutcome::Unobserved,
            Self::Failed(_) => ScopeOutcome::Failed,
            Self::Partial(_) => ScopeOutcome::Partial,
            Self::Complete(_) => ScopeOutcome::Complete,
        }
    }
}

impl core::fmt::Debug for PulumiImportOutcome<'_, '_, '_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unobserved => formatter.write_str("Unobserved"),
            Self::Failed(error) => formatter.debug_tuple("Failed").field(error).finish(),
            Self::Partial(import) => formatter
                .debug_tuple("Partial")
                .field(&import.source())
                .field(&import.coverage())
                .finish(),
            Self::Complete(import) => formatter
                .debug_tuple("Complete")
                .field(&import.source())
                .field(&import.coverage())
                .finish(),
        }
    }
}

pub struct PulumiImportPublication<'artifact, 'source, 'inventory> {
    outcome: PulumiImportOutcome<'artifact, 'source, 'inventory>,
}

impl<'artifact, 'source, 'inventory> Default
    for PulumiImportPublication<'artifact, 'source, 'inventory>
{
    fn default() -> Self {
        Self {
            outcome: PulumiImportOutcome::Unobserved,
        }
    }
}

impl<'artifact, 'source, 'inventory> PulumiImportPublication<'artifact, 'source, 'inventory> {
    #[must_use]
    pub fn outcome(&self) -> &PulumiImportOutcome<'artifact, 'source, 'inventory> {
        &self.outcome
    }

    pub fn replace(
        &mut self,
        evidence: PulumiExportEvidence<'artifact, 'source>,
        graph: &CanonicalGraph<'inventory>,
        provider_scopes: &[PulumiProviderScope<'_>],
    ) {
        self.outcome = ingest_pulumi_export(evidence, graph, provider_scopes);
    }
}

#[must_use]
pub fn ingest_pulumi_export<'artifact, 'source, 'inventory>(
    evidence: PulumiExportEvidence<'artifact, 'source>,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &[PulumiProviderScope<'_>],
) -> PulumiImportOutcome<'artifact, 'source, 'inventory> {
    let (supplied, read_succeeded, artifact) = match evidence {
        PulumiExportEvidence::NotSupplied => return PulumiImportOutcome::Unobserved,
        PulumiExportEvidence::ReadFailed => (true, false, None),
        PulumiExportEvidence::Supplied(supplied_evidence) => (true, true, Some(supplied_evidence)),
    };
    match artifact {
        Some(present_evidence) => {
            match ingest_supplied_artifact(&present_evidence, graph, provider_scopes) {
                Ok(import) => publish_import(import),
                Err(error) => failed_import(
                    classify_delivery(supplied, read_succeeded, false, false),
                    &error,
                ),
            }
        }
        None => failed_import(
            classify_delivery(supplied, read_succeeded, false, false),
            &PulumiIngestError::ReadFailed,
        ),
    }
}

fn failed_import<'artifact, 'source, 'inventory>(
    decision: decision::DeliveryDecision,
    error: &PulumiIngestError,
) -> PulumiImportOutcome<'artifact, 'source, 'inventory> {
    match decision {
        decision::DeliveryDecision::Failed => PulumiImportOutcome::Failed(*error),
        decision::DeliveryDecision::Unobserved => PulumiImportOutcome::Unobserved,
        decision::DeliveryDecision::Partial | decision::DeliveryDecision::Complete => {
            PulumiImportOutcome::Failed(PulumiIngestError::ProjectionMismatch)
        }
    }
}

fn publish_import<'artifact, 'source, 'inventory>(
    import: PulumiImport<'artifact, 'source, 'inventory>,
) -> PulumiImportOutcome<'artifact, 'source, 'inventory> {
    let complete = import.coverage() == ScopeOutcome::Complete;
    match classify_delivery(true, true, true, complete) {
        decision::DeliveryDecision::Complete => PulumiImportOutcome::Complete(import),
        decision::DeliveryDecision::Partial => PulumiImportOutcome::Partial(import),
        decision::DeliveryDecision::Unobserved | decision::DeliveryDecision::Failed => {
            PulumiImportOutcome::Failed(PulumiIngestError::ProjectionMismatch)
        }
    }
}

fn ingest_supplied_artifact<'artifact, 'source, 'inventory>(
    evidence: &PulumiArtifactEvidence<'artifact, 'source>,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &[PulumiProviderScope<'_>],
) -> Result<PulumiImport<'artifact, 'source, 'inventory>, PulumiIngestError> {
    if evidence.file.path != evidence.source.path {
        return Err(PulumiIngestError::ArtifactIdentityMismatch);
    }
    if let Some(provenance) = evidence.provenance
        && (provenance.kind() != SourceKind::Pulumi || provenance.key() != evidence.source)
    {
        return Err(PulumiIngestError::ArtifactIdentityMismatch);
    }
    parse_source_provenance(
        evidence.source.repository,
        evidence.source.revision,
        evidence.source.path,
        SourceKind::Pulumi,
    )
    .map_err(PulumiIngestError::InvalidSource)?;
    let parsed = ParsedPulumiArtifact::parse(evidence.file, evidence.source, evidence.provenance)
        .map_err(PulumiIngestError::Export)?;
    let projected = bind_match_indices(parsed.export(), graph, provider_scopes)?;
    let complete_inventory = graph.coverage() == SnapshotCoverage::Complete;
    let delivery = classify_delivery(true, true, true, complete_inventory);
    if !publishes_export(delivery) {
        return Err(PulumiIngestError::ProjectionMismatch);
    }
    let coverage = if has_complete_coverage(delivery) {
        ScopeOutcome::Complete
    } else {
        ScopeOutcome::Partial
    };
    Ok(PulumiImport {
        parsed,
        matches: projected,
        coverage,
    })
}

fn bind_match_indices<'inventory>(
    export: &super::pulumi_export::PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &[PulumiProviderScope<'_>],
) -> Result<Vec<PulumiImportMatch<'inventory>>, PulumiIngestError> {
    let mut projected = Vec::new();
    projected
        .try_reserve_exact(export.resources().len())
        .map_err(|_| PulumiIngestError::Matching(PulumiMatchError::Allocation))?;
    let mut index = 0usize;
    let visited = try_visit_pulumi_matches(export, graph, provider_scopes, |matched| {
        let Some(declaration) = export.resources().get(index) else {
            return Err(PulumiIngestError::ProjectionMismatch);
        };
        let projected_match = match matched {
            PulumiResourceMatch::Linked {
                declaration: matched_declaration,
                inventory_resource,
                evidence,
            } => {
                if !core::ptr::eq(declaration, matched_declaration) {
                    return Err(PulumiIngestError::ProjectionMismatch);
                }
                PulumiImportMatch::Linked {
                    declaration_index: index,
                    inventory_resource,
                    evidence,
                }
            }
            PulumiResourceMatch::Unresolved {
                declaration: matched_declaration,
                reason,
            } => {
                if !core::ptr::eq(declaration, matched_declaration) {
                    return Err(PulumiIngestError::ProjectionMismatch);
                }
                PulumiImportMatch::Unresolved {
                    declaration_index: index,
                    reason,
                }
            }
            PulumiResourceMatch::NonCloud {
                declaration: matched_declaration,
            } => {
                if !core::ptr::eq(declaration, matched_declaration) {
                    return Err(PulumiIngestError::ProjectionMismatch);
                }
                PulumiImportMatch::NonCloud {
                    declaration_index: index,
                }
            }
        };
        index = index
            .checked_add(1)
            .ok_or(PulumiIngestError::ProjectionMismatch)?;
        projected.push(projected_match);
        Ok(())
    });
    match visited {
        Ok(()) if index == export.resources().len() => Ok(projected),
        Ok(()) => Err(PulumiIngestError::ProjectionMismatch),
        Err(MatchVisitError::Matching(error)) => Err(PulumiIngestError::Matching(error)),
        Err(MatchVisitError::Visitor(error)) => Err(error),
    }
}
