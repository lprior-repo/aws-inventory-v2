#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::cdk_assembly::{ArtifactFile, AssemblyError};
use super::cdk_declarations::{AssemblyCoverage, AssemblyDeclarations, extract_declarations};
use super::cloudformation_resources::CfnDeclaration;
use super::git_source::{SourceKey, SourceKind, SourceProvenance};
use super::pulumi_export::{PulumiError, PulumiResource, parse_pulumi_export};
use super::pulumi_matching::{
    try_visit_pulumi_matches as match_pulumi,
    try_visit_pulumi_matches_with_candidates as match_pulumi_with_candidates,
    MatchVisitError, PulumiInventoryCandidates, PulumiProviderScope, PulumiResourceMatch,
};
use crate::maps::graph::CanonicalGraph;
use super::terraform_state::{TfCapturedState, TfResource, TfStateError};

mod decision;

const MAX_CDK_PROVENANCE_ENTRIES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ArtifactDeclaration<'declaration, 'artifact, D> {
    declaration: &'declaration D,
    key: SourceKey<'artifact>,
    kind: SourceKind,
}

#[cfg(inventory_verus)]
verus! {
    impl<'declaration, 'artifact, D> ArtifactDeclaration<'declaration, 'artifact, D> {
        pub closed spec fn payload(&self) -> (&'declaration D, SourceKey<'artifact>, SourceKind) {
            (self.declaration, self.key, self.kind)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'declaration, 'artifact, D> ArtifactDeclaration<'declaration, 'artifact, D> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result.payload() == (declaration, key, kind),))]
    fn bind(
        declaration: &'declaration D,
        key: SourceKey<'artifact>,
        kind: SourceKind,
    ) -> Self {
        Self {
            declaration,
            key,
            kind,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().0,))]
    pub(crate) fn declaration(&self) -> &'declaration D {
        self.declaration
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().1,))]
    pub(crate) fn key(&self) -> SourceKey<'artifact> {
        self.key
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().2,))]
    pub(crate) fn kind(&self) -> SourceKind {
        self.kind
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct SourceLinkedDeclaration<'declaration, 'source, D> {
    declaration: &'declaration D,
    source: SourceKey<'source>,
    kind: SourceKind,
}

#[cfg(inventory_verus)]
verus! {
    impl<'declaration, 'source, D> SourceLinkedDeclaration<'declaration, 'source, D> {
        pub closed spec fn payload(&self) -> (&'declaration D, SourceKey<'source>, SourceKind) {
            (self.declaration, self.source, self.kind)
        }
    }
}

impl<'declaration, 'source, D> SourceLinkedDeclaration<'declaration, 'source, D> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().0,))]
    pub fn declaration(&self) -> &'declaration D {
        self.declaration
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().1,))]
    pub fn source(&self) -> SourceKey<'source> {
        self.source
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payload().2,))]
    pub fn kind(&self) -> SourceKind {
        self.kind
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub enum DeclarationAssociation<'declaration, 'path, 'source, D> {
    SourceLinked(SourceLinkedDeclaration<'declaration, 'source, D>),
    SourceUnknown {
        declaration: &'declaration D,
        artifact_path: &'path str,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    decision::association_matches(result, artifact, provenance),
))]
fn associate_artifact<'declaration, 'path, 'source, D>(
    artifact: ArtifactDeclaration<'declaration, 'path, D>,
    provenance: Option<&SourceProvenance<'source>>,
) -> DeclarationAssociation<'declaration, 'path, 'source, D> {
    decision::associate(artifact, provenance)
}

fn index_cdk_provenance<'artifact, 'source>(
    files: &[ArtifactFile<'artifact>],
    repository: &str,
    revision: &str,
    provenance: &[SourceProvenance<'source>],
) -> Result<Vec<(&'artifact str, Option<SourceProvenance<'source>>)>, AssemblyError> {
    let mut indexed = Vec::new();
    indexed
        .try_reserve_exact(files.len())
        .map_err(|_| AssemblyError::LimitExceeded)?;
    indexed.extend(
        files
            .iter()
            .filter(|file| file.path.len() <= super::git_source::MAX_ARTIFACT_PATH_BYTES)
            .map(|file| (file.path, None)),
    );
    indexed.sort_unstable_by(|left, right| left.0.cmp(right.0));
    indexed.dedup_by(|left, right| left.0 == right.0);

    for source in provenance {
        let key = source.key();
        if key.repository != repository
            || key.revision != revision
            || source.kind() != SourceKind::Cdk
        {
            continue;
        }
        if let Ok(index) = indexed.binary_search_by(|(path, _)| path.cmp(&key.path))
            && let Some((_, selected)) = indexed.get_mut(index)
            && selected.is_none()
        {
            *selected = Some(*source);
        }
    }
    Ok(indexed)
}

pub fn visit_cdk_associations<'artifact, 'source>(
    manifest: &[u8],
    files: &[ArtifactFile<'artifact>],
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: &[SourceProvenance<'source>],
    mut visit: impl FnMut(DeclarationAssociation<'_, '_, 'source, CfnDeclaration>),
) -> Result<AssemblyDeclarations<'artifact>, AssemblyError> {
    if provenance.len() > MAX_CDK_PROVENANCE_ENTRIES {
        return Err(AssemblyError::LimitExceeded);
    }
    let report = extract_declarations(manifest, files)?;
    if report.coverage() != AssemblyCoverage::Complete {
        return Ok(report);
    }
    let indexed_provenance = if !provenance.is_empty() && report.declarations().next().is_some() {
        index_cdk_provenance(files, repository, revision, provenance)?
    } else {
        Vec::new()
    };

    for declaration in report.declarations() {
        let artifact_key = SourceKey {
            repository,
            revision,
            path: declaration.template_path,
        };
        let source = indexed_provenance
            .binary_search_by(|(path, _)| path.cmp(&declaration.template_path))
            .ok()
            .and_then(|index| indexed_provenance.get(index))
            .and_then(|(_, source)| source.as_ref());
        let artifact = ArtifactDeclaration::bind(
            declaration.resource,
            artifact_key,
            SourceKind::Cdk,
        );
        visit(associate_artifact(artifact, source));
    }
    Ok(report)
}


pub fn visit_cloudformation_associations<'artifact, 'source>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    mut visit: impl FnMut(
        DeclarationAssociation<'_, 'artifact, 'source, CfnDeclaration>,
    ),
) -> Result<(), super::cloudformation_resources::TemplateError> {
    let declarations = super::cloudformation_resources::parse_template(artifact_file.bytes)?;
    let artifact_key = SourceKey {
        repository,
        revision,
        path: artifact_file.path,
    };
    for declaration in declarations.iter() {
        let artifact = ArtifactDeclaration::bind(
            declaration,
            artifact_key,
            SourceKind::CloudFormation,
        );
        visit(associate_artifact(artifact, provenance));
    }
    Ok(())
}

pub fn visit_terraform_associations<'artifact, 'source>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, TfResource>),
) -> Result<(), TfStateError> {
    visit_terraform_associations_with_kind(
        artifact_file,
        repository,
        revision,
        SourceKind::Terraform,
        provenance,
        visit,
    )
}

pub fn visit_opentofu_associations<'artifact, 'source>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, TfResource>),
) -> Result<(), TfStateError> {
    visit_terraform_associations_with_kind(
        artifact_file,
        repository,
        revision,
        SourceKind::OpenTofu,
        provenance,
        visit,
    )
}

fn visit_terraform_associations_with_kind<'artifact, 'source>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    kind: SourceKind,
    provenance: Option<&SourceProvenance<'source>>,
    mut visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, TfResource>),
) -> Result<(), TfStateError> {
    let captured = TfCapturedState::parse(artifact_file.bytes)?;
    let artifact_key = SourceKey {
        repository,
        revision,
        path: artifact_file.path,
    };
    for declaration in captured.state().resources() {
        let artifact = ArtifactDeclaration::bind(declaration, artifact_key, kind);
        visit(associate_artifact(artifact, provenance));
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
pub(crate) struct ParsedPulumiArtifact<'artifact, 'source> {
    file: ArtifactFile<'artifact>,
    export: super::pulumi_export::PulumiExport,
    source: SourceKey<'artifact>,
    provenance: Option<&'source SourceProvenance<'source>>,
}

impl core::fmt::Debug for ParsedPulumiArtifact<'_, '_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("ParsedPulumiArtifact")
            .field("path", &self.file.path)
            .field("export", &self.export)
            .field("source", &self.source)
            .field("provenance", &self.provenance)
            .finish()
    }
}

impl<'artifact, 'source> ParsedPulumiArtifact<'artifact, 'source> {
    pub(crate) fn parse(
        file: ArtifactFile<'artifact>,
        source: SourceKey<'artifact>,
        provenance: Option<&'source SourceProvenance<'source>>,
    ) -> Result<Self, PulumiError> {
        if file.path != source.path {
            return Err(PulumiError::MalformedExport);
        }
        let export = parse_pulumi_export(file.bytes)?;
        Ok(Self {
            file,
            export,
            source,
            provenance,
        })
    }

    pub(crate) fn export(&self) -> &super::pulumi_export::PulumiExport {
        &self.export
    }

    pub(crate) fn artifact_file(&self) -> ArtifactFile<'artifact> {
        self.file
    }

    pub(crate) fn source(&self) -> SourceKey<'artifact> {
        self.source
    }

    pub(crate) fn provenance(&self) -> Option<&'source SourceProvenance<'source>> {
        self.provenance
    }
}

pub(crate) fn visit_parsed_pulumi_associations<'artifact, 'source>(
    parsed: &ParsedPulumiArtifact<'artifact, 'source>,
    mut visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, PulumiResource>),
) {
    for declaration in parsed.export.resources() {
        let artifact = ArtifactDeclaration::bind(declaration, parsed.source, SourceKind::Pulumi);
        visit(associate_artifact(artifact, parsed.provenance));
    }
}

pub fn visit_pulumi_associations<'artifact, 'source>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&'source SourceProvenance<'source>>,
    visit: impl FnMut(DeclarationAssociation<'_, 'artifact, 'source, PulumiResource>),
) -> Result<(), PulumiError> {
    let source = SourceKey {
        repository,
        revision,
        path: artifact_file.path,
    };
    let parsed = ParsedPulumiArtifact::parse(artifact_file, source, provenance)?;
    visit_parsed_pulumi_associations(&parsed, visit);
    Ok(())
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PulumiAssociationError<E = std::convert::Infallible> {
    #[error(transparent)]
    Export(#[from] PulumiError),
    #[error(transparent)]
    Match(#[from] crate::iac::pulumi_matching::PulumiMatchError),
    #[error("Pulumi association visitor failed")]
    Visitor(E),
}

pub type PulumiAssociatedMatch<'declaration, 'inventory, 'path, 'source> = (
    DeclarationAssociation<'declaration, 'path, 'source, PulumiResource>,
    PulumiResourceMatch<'declaration, 'inventory>,
);

#[derive(Clone, Copy, Debug)]
pub struct PulumiMatchContext<'scope, 'inventory, 'provider> {
    pub graph: &'scope CanonicalGraph<'inventory>,
    pub candidates: PulumiInventoryCandidates<'inventory>,
    pub provider_scopes: &'scope [PulumiProviderScope<'provider>],
}

pub fn visit_pulumi_matches<'artifact, 'source, 'inventory>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &[PulumiProviderScope<'_>],
    mut visit: impl FnMut(PulumiAssociatedMatch<'_, 'inventory, 'artifact, 'source>),
) -> Result<(), PulumiAssociationError> {
    try_visit_pulumi_matches_with(
        artifact_file,
        repository,
        revision,
        provenance,
        graph,
        provider_scopes,
        |matched| {
            visit(matched);
            Ok::<(), std::convert::Infallible>(())
        },
    )
}

pub fn try_visit_pulumi_matches_with<'artifact, 'source, 'inventory, E>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &[PulumiProviderScope<'_>],
    mut visit: impl FnMut(PulumiAssociatedMatch<'_, 'inventory, 'artifact, 'source>) -> Result<(), E>,
) -> Result<(), PulumiAssociationError<E>> {
    let export = parse_pulumi_export(artifact_file.bytes)?;
    let artifact_key = SourceKey {
        repository,
        revision,
        path: artifact_file.path,
    };
    match_pulumi(&export, graph, provider_scopes, |matched| {
        let declaration = match matched {
            PulumiResourceMatch::Linked { declaration, .. }
            | PulumiResourceMatch::Unresolved { declaration, .. }
            | PulumiResourceMatch::NonCloud { declaration } => declaration,
        };
        let artifact = ArtifactDeclaration::bind(declaration, artifact_key, SourceKind::Pulumi);
        visit((associate_artifact(artifact, provenance), matched))
    })
    .map_err(|error| match error {
        MatchVisitError::Matching(error) => PulumiAssociationError::Match(error),
        MatchVisitError::Visitor(error) => PulumiAssociationError::Visitor(error),
    })
}

pub fn visit_pulumi_matches_with_candidates<'artifact, 'source, 'inventory, 'scope, 'provider>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    context: PulumiMatchContext<'scope, 'inventory, 'provider>,
    mut visit: impl FnMut(PulumiAssociatedMatch<'_, 'inventory, 'artifact, 'source>),
) -> Result<(), PulumiAssociationError> {
    try_visit_pulumi_matches_with_candidates(
        artifact_file,
        repository,
        revision,
        provenance,
        context,
        |matched| {
            visit(matched);
            Ok::<(), std::convert::Infallible>(())
        },
    )
}

pub fn try_visit_pulumi_matches_with_candidates<
    'artifact,
    'source,
    'inventory,
    'scope,
    'provider,
    E,
>(
    artifact_file: ArtifactFile<'artifact>,
    repository: &'artifact str,
    revision: &'artifact str,
    provenance: Option<&SourceProvenance<'source>>,
    context: PulumiMatchContext<'scope, 'inventory, 'provider>,
    mut visit: impl FnMut(PulumiAssociatedMatch<'_, 'inventory, 'artifact, 'source>) -> Result<(), E>,
) -> Result<(), PulumiAssociationError<E>> {
    let PulumiMatchContext {
        graph,
        candidates,
        provider_scopes,
    } = context;
    let export = parse_pulumi_export(artifact_file.bytes)?;
    let artifact_key = SourceKey {
        repository,
        revision,
        path: artifact_file.path,
    };
    match_pulumi_with_candidates(
        &export,
        graph,
        candidates,
        provider_scopes,
        |matched| {
            let declaration = match matched {
                PulumiResourceMatch::Linked { declaration, .. }
                | PulumiResourceMatch::Unresolved { declaration, .. }
                | PulumiResourceMatch::NonCloud { declaration } => declaration,
            };
            let artifact = ArtifactDeclaration::bind(declaration, artifact_key, SourceKind::Pulumi);
            visit((associate_artifact(artifact, provenance), matched))
        },
    )
    .map_err(|error| match error {
        MatchVisitError::Matching(error) => PulumiAssociationError::Match(error),
        MatchVisitError::Visitor(error) => PulumiAssociationError::Visitor(error),
    })
}

#[cfg(kani)]
mod verification {
    use super::{DeclarationAssociation, SourceKey, associate_declaration};
    use crate::iac::git_source::{
        ProvenanceError, SourceKind, SourceProvenance, parse_source_provenance,
    };

    fn provenance(revision: &str, kind: SourceKind) -> Option<SourceProvenance<'_>> {
        parse_source_provenance(
            "https://example.com/inventory",
            revision,
            "iac/main.tf",
            kind,
        )
        .ok()
    }

    #[kani::proof]
    #[kani::unwind(72)]
    fn same_artifact_at_distinct_revisions_keeps_distinct_source_identities() {
        let reverse_revisions: bool = kani::any();
        let revision_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let revision_b = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab";
        let (first_revision, second_revision) = if reverse_revisions {
            (revision_b, revision_a)
        } else {
            (revision_a, revision_b)
        };
        let Some(first_source) = provenance(first_revision, SourceKind::Terraform) else {
            assert!(false);
            return;
        };
        let Some(second_source) = provenance(second_revision, SourceKind::Terraform) else {
            assert!(false);
            return;
        };
        let declaration = "aws_instance_does_not_identify_its_source_file";

        let first = associate_declaration(
            &declaration,
            first_source.key(),
            SourceKind::Terraform,
            Some(&first_source),
        );
        let second = associate_declaration(
            &declaration,
            second_source.key(),
            SourceKind::Terraform,
            Some(&second_source),
        );
        assert!(matches!(
            &first,
            DeclarationAssociation::SourceLinked(linked)
                if core::ptr::eq(linked.declaration(), &declaration)
                    && linked.source() == first_source.key()
                    && linked.kind() == SourceKind::Terraform
        ));
        assert!(matches!(
            &second,
            DeclarationAssociation::SourceLinked(linked)
                if core::ptr::eq(linked.declaration(), &declaration)
                    && linked.source() == second_source.key()
                    && linked.kind() == SourceKind::Terraform
        ));
        let (first_key, second_key) = match (first, second) {
            (
                DeclarationAssociation::SourceLinked(first),
                DeclarationAssociation::SourceLinked(second),
            ) => (first.source, second.source),
            _ => {
                assert!(false);
                return;
            }
        };
        assert_eq!(first_key.repository, "https://example.com/inventory");
        assert_eq!(second_key.repository, "https://example.com/inventory");
        assert_eq!(first_key.path, "iac/main.tf");
        assert_eq!(second_key.path, "iac/main.tf");
        assert_eq!(first_key.revision, first_revision);
        assert_eq!(second_key.revision, second_revision);
        assert_eq!(first_key, first_source.key());
        assert_eq!(second_key, second_source.key());
        assert_eq!(first_key.repository, second_key.repository);
        assert_eq!(first_key.path, second_key.path);
        let crossed = associate_declaration(
            &declaration,
            first_key,
            SourceKind::Terraform,
            Some(&second_source),
        );
        assert!(matches!(
            crossed,
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path: "iac/main.tf",
            } if core::ptr::eq(found, &declaration)
        ));
        assert_ne!(first_key.revision, second_key.revision);
        assert_ne!(first_key, second_key);
        kani::cover!(reverse_revisions);
        kani::cover!(!reverse_revisions);
    }

    #[kani::proof]
    #[kani::unwind(72)]
    fn exact_identity_and_kind_control_full_public_association_results() {
        let selected: u8 = kani::any();
        let Some(source) = provenance(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            SourceKind::Terraform,
        ) else {
            assert!(false);
            return;
        };
        let declaration = "db-prod-resource";
        let (repository, revision, path, kind, supplied) = match selected {
            0 => (
                "https://example.com/inventory",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "iac/main.tf",
                SourceKind::Terraform,
                true,
            ),
            1 => (
                "https://example.com/other",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "iac/main.tf",
                SourceKind::Terraform,
                true,
            ),
            2 => (
                "https://example.com/inventory",
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "iac/main.tf",
                SourceKind::Terraform,
                true,
            ),
            3 => (
                "https://example.com/inventory",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "iac/main.tg",
                SourceKind::Terraform,
                true,
            ),
            4 => (
                "https://example.com/inventory",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "../main.tf",
                SourceKind::Terraform,
                true,
            ),
            5 => (
                "https://example.com/inventory",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "iac/main.tf",
                SourceKind::OpenTofu,
                true,
            ),
            _ => (
                "https://example.com/inventory",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "iac/main.tf",
                SourceKind::Terraform,
                false,
            ),
        };
        let expected = SourceKey {
            repository,
            revision,
            path,
        };
        let result =
            associate_declaration(&declaration, expected, kind, supplied.then_some(&source));

        if selected == 0 {
            assert!(matches!(
                &result,
                DeclarationAssociation::SourceLinked(linked)
                    if core::ptr::eq(linked.declaration(), &declaration)
                        && linked.source() == expected
                        && linked.source() == source.key()
                        && linked.kind() == SourceKind::Terraform
            ));
            kani::cover!(matches!(&result, DeclarationAssociation::SourceLinked(_)));
        } else {
            assert!(matches!(
                &result,
                DeclarationAssociation::SourceUnknown {
                    declaration: found,
                    artifact_path
                } if core::ptr::eq(*found, &declaration) && *artifact_path == path
            ));
            kani::cover!(matches!(
                &result,
                DeclarationAssociation::SourceUnknown { .. }
            ));
        }
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected == 3);
        kani::cover!(selected == 4);
        kani::cover!(selected == 5);
        kani::cover!(selected > 5);
    }

    fn assert_linked_for<D>(
        result: &DeclarationAssociation<'_, '_, '_, D>,
        declaration: &D,
        expected: SourceKey<'_>,
        kind: SourceKind,
    ) {
        assert!(matches!(
            result,
            DeclarationAssociation::SourceLinked(linked)
                if core::ptr::eq(linked.declaration(), declaration)
                    && linked.source() == expected
                    && linked.kind() == kind
        ));
    }

    fn is_unknown_for<D>(
        result: &DeclarationAssociation<'_, '_, '_, D>,
        declaration: &D,
        path: &str,
    ) -> bool {
        matches!(
            result,
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path,
            } if core::ptr::eq(*found, declaration) && *artifact_path == path
        )
    }

    #[kani::proof]
    #[kani::unwind(72)]
    fn provenance_revision_bounds_reach_public_association_results() {
        let selected: u8 = kani::any();
        let revision = match selected {
            0 => "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            1 => "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            2 => "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            3 => "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            4 | 6 => "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            5 => "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            _ => "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        };
        assert_eq!(
            revision.len(),
            match selected {
                0 => 39,
                2 => 41,
                3 => 63,
                4 | 6 => 64,
                5 => 65,
                _ => 40,
            }
        );
        let repository = "https://example.com/inventory";
        let path = "iac/main.tf";
        let kind = SourceKind::Terraform;
        let declaration = "captured-resource-declaration";
        let baseline_revision = "cccccccccccccccccccccccccccccccccccccccc";
        let baseline = match parse_source_provenance(repository, baseline_revision, path, kind) {
            Ok(source) => source,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let baseline_result =
            associate_declaration(&declaration, baseline.key(), kind, Some(&baseline));
        assert_linked_for(&baseline_result, &declaration, baseline.key(), kind);
        let expected = SourceKey {
            repository,
            revision,
            path,
        };
        let parsed = parse_source_provenance(repository, revision, path, kind);
        let result = associate_declaration(&declaration, expected, kind, parsed.as_ref().ok());
        match selected {
            1 | 4 | 6 => {
                let accepted = match &parsed {
                    Ok(source) => source,
                    Err(_) => {
                        assert!(false);
                        return;
                    }
                };
                assert_eq!(accepted.key(), expected);
                assert_linked_for(&result, &declaration, expected, kind);
                let alternate_revision = match selected {
                    1 => "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    6 => concat!(
                        "bbbbbbbbbbbbbbbb",
                        "bbbbbbbbbbbbbbbb",
                        "bbbbbbbbbbbbbbbb",
                        "bbbbbbbbbbbbbbbc",
                    ),
                    _ => "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                };
                let alternate =
                    match parse_source_provenance(repository, alternate_revision, path, kind) {
                        Ok(source) => source,
                        Err(_) => {
                            assert!(false);
                            return;
                        }
                    };
                let alternate_expected = SourceKey {
                    revision: alternate_revision,
                    ..expected
                };
                assert_eq!(alternate.key(), alternate_expected);
                let alternate_result =
                    associate_declaration(&declaration, alternate_expected, kind, Some(&alternate));
                assert_linked_for(&alternate_result, &declaration, alternate_expected, kind);
                assert_ne!(result, alternate_result);

                let crossed = associate_declaration(&declaration, expected, kind, Some(&alternate));
                let reverse_crossed =
                    associate_declaration(&declaration, alternate_expected, kind, Some(accepted));
                let crossed_is_unknown = is_unknown_for(&crossed, &declaration, path);
                let reverse_crossed_is_unknown =
                    is_unknown_for(&reverse_crossed, &declaration, path);
                assert!(crossed_is_unknown);
                assert!(reverse_crossed_is_unknown);
                kani::cover!(
                    selected == 6 && crossed_is_unknown && reverse_crossed_is_unknown,
                    "adjacent 64-digit revisions link separately and never cross-link"
                );
                let repeated = associate_declaration(&declaration, expected, kind, Some(accepted));
                assert_linked_for(&repeated, &declaration, expected, kind);
                kani::cover!(matches!(&result, DeclarationAssociation::SourceLinked(_)));
            }
            _ => {
                assert_eq!(&parsed, &Err(ProvenanceError::InvalidRevision));
                assert!(is_unknown_for(&result, &declaration, path));
                kani::cover!(matches!(
                    &result,
                    DeclarationAssociation::SourceUnknown { .. }
                ));
            }
        }
        assert_eq!(
            associate_declaration(&declaration, baseline.key(), kind, Some(&baseline),),
            baseline_result
        );
        kani::cover!(selected == 0);
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected == 3);
        kani::cover!(selected == 4);
        kani::cover!(selected == 5);
        kani::cover!(selected > 6);
    }
}
