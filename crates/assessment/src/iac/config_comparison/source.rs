use super::{
    ComparisonSource, ConfigComparisonError, DeclarationSourceAssociation,
    DeclarationSourceUnknownReason,
};
use crate::iac::cdk_assembly::ArtifactFile;
use crate::iac::declared_config::{DeclaredConfigPreview, DeclaredConfigPreviewInput};
use crate::iac::git_source::{SourceKind, SourceProvenance};
use crate::iac::source_association::{
    DeclarationAssociation, visit_cdk_associations, visit_cloudformation_associations,
    visit_opentofu_associations, visit_pulumi_associations, visit_terraform_associations,
};
use crate::iac::{
    cloudformation_resources::CfnDeclaration, pulumi_export::PulumiResource,
    terraform_state::TfResource,
};
use std::{cell::RefCell, cmp::Ordering, sync::Arc};

const MAX_SOURCE_PROVENANCE_ENTRIES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
struct DeclarationKey<'id, 'artifact> {
    kind: SourceKind,
    id: &'id str,
    artifact_path: Option<&'artifact str>,
    resource_type: &'id str,
    physical_id: Option<&'id str>,
}

struct LookupEntry<'id, 'artifact> {
    key: DeclarationKey<'id, 'artifact>,
    index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProvenancePath<'a> {
    kind: SourceKind,
    path: &'a str,
}

struct ProvenanceIndex<'a> {
    ambiguous: Box<[ProvenancePath<'a>]>,
}

impl<'source> ProvenanceIndex<'source> {
    fn new(
        provenance: &[SourceProvenance<'source>],
        repository: &str,
        revision: &str,
    ) -> Result<Self, ConfigComparisonError> {
        if provenance.len() > MAX_SOURCE_PROVENANCE_ENTRIES {
            return Err(ConfigComparisonError::SourceProvenanceLimitExceeded);
        }
        let mut paths = Vec::new();
        paths
            .try_reserve_exact(provenance.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        for source in provenance {
            let key = source.key();
            if key.repository == repository && key.revision == revision {
                paths.push(ProvenancePath {
                    kind: source.kind(),
                    path: key.path,
                });
            }
        }
        paths.sort_unstable_by(provenance_path_order);
        let mut ambiguous = Vec::new();
        ambiguous
            .try_reserve_exact(paths.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        for (index, current) in paths.iter().enumerate() {
            if paths
                .get(index.saturating_add(1))
                .is_some_and(|next| next == current)
                && (index == 0
                    || paths
                        .get(index.saturating_sub(1))
                        .is_none_or(|previous| previous != current))
            {
                ambiguous.push(*current);
            }
        }
        Ok(Self {
            ambiguous: ambiguous.into_boxed_slice(),
        })
    }

    fn is_ambiguous(&self, kind: SourceKind, path: &str) -> bool {
        let key = ProvenancePath { kind, path };
        self.ambiguous
            .binary_search_by(|candidate| provenance_path_order(candidate, &key))
            .is_ok()
    }
}

fn provenance_path_order(left: &ProvenancePath<'_>, right: &ProvenancePath<'_>) -> Ordering {
    kind_order(left.kind)
        .cmp(&kind_order(right.kind))
        .then_with(|| left.path.cmp(right.path))
}

fn input_artifact_path<'path>(files: &'path [ArtifactFile<'_>], path: &str) -> Option<&'path str> {
    files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.path)
}

struct CdkStackPath<'preview, 'path> {
    stack_id: &'preview str,
    path: &'path str,
}

struct AssociationMatcher<'preview, 'artifact> {
    entries: Vec<LookupEntry<'preview, 'artifact>>,
    associations: RefCell<Vec<Option<Arc<DeclarationSourceAssociation>>>>,
    ambiguous: RefCell<Vec<bool>>,
    failed: std::cell::Cell<bool>,
}

impl<'preview, 'artifact> AssociationMatcher<'preview, 'artifact> {
    fn new(
        input: DeclaredConfigPreviewInput<'artifact>,
        previews: &'preview [DeclaredConfigPreview],
    ) -> Result<Self, ConfigComparisonError> {
        let stack_paths = cdk_stack_paths(input, previews)?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(previews.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        for (index, preview) in previews.iter().enumerate() {
            if let Some(key) = preview_key(input, preview, stack_paths.as_deref()) {
                entries.push(LookupEntry { key, index });
            }
        }
        entries.sort_unstable_by(|left, right| key_order(&left.key, &right.key));
        let mut associations = Vec::new();
        associations
            .try_reserve_exact(previews.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        associations.resize_with(previews.len(), || None);
        let mut ambiguous = Vec::new();
        ambiguous
            .try_reserve_exact(previews.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        ambiguous.resize(previews.len(), false);
        Ok(Self {
            entries,
            associations: RefCell::new(associations),
            ambiguous: RefCell::new(ambiguous),
            failed: std::cell::Cell::new(false),
        })
    }

    fn locate<'key_id, 'key_artifact>(
        &self,
        key: &DeclarationKey<'key_id, 'key_artifact>,
    ) -> Option<(usize, usize, usize)> {
        let position = self
            .entries
            .binary_search_by(|entry| key_order(&entry.key, key))
            .ok()?;
        let mut first = position;
        while let Some(previous) = first.checked_sub(1)
            && self
                .entries
                .get(previous)
                .is_some_and(|entry| keys_equal(&entry.key, key))
        {
            first = previous;
        }
        let mut end = position.saturating_add(1);
        while self
            .entries
            .get(end)
            .is_some_and(|entry| keys_equal(&entry.key, key))
        {
            end = end.saturating_add(1);
        }
        Some((position, first, end))
    }

    fn associate<'key_id, 'key_artifact>(
        &self,
        key: DeclarationKey<'key_id, 'key_artifact>,
        association: Arc<DeclarationSourceAssociation>,
        ambiguous_provenance: bool,
    ) {
        let Some((position, first, end)) = self.locate(&key) else {
            return;
        };
        if end.saturating_sub(first) != 1 {
            self.mark_ambiguous(first, end);
            return;
        }
        let Some(index) = self.entries.get(position).map(|entry| entry.index) else {
            self.failed.set(true);
            return;
        };
        let Ok(mut associations) = self.associations.try_borrow_mut() else {
            self.failed.set(true);
            return;
        };
        let Some(slot) = associations.get_mut(index) else {
            self.failed.set(true);
            return;
        };
        let Ok(mut ambiguous) = self.ambiguous.try_borrow_mut() else {
            self.failed.set(true);
            return;
        };
        let Some(flag) = ambiguous.get_mut(index) else {
            self.failed.set(true);
            return;
        };
        if slot.is_some() || *flag {
            *flag = true;
            return;
        }
        *slot = Some(if ambiguous_provenance {
            unknown_association(DeclarationSourceUnknownReason::AmbiguousProvenance)
        } else {
            association
        });
    }

    fn mark_ambiguous(&self, first: usize, end: usize) {
        let Ok(mut ambiguous) = self.ambiguous.try_borrow_mut() else {
            self.failed.set(true);
            return;
        };
        let Some(entries) = self.entries.get(first..end) else {
            self.failed.set(true);
            return;
        };
        for entry in entries {
            let Some(flag) = ambiguous.get_mut(entry.index) else {
                self.failed.set(true);
                return;
            };
            *flag = true;
        }
    }

    fn finish(self) -> Result<Box<[Arc<DeclarationSourceAssociation>]>, ConfigComparisonError> {
        let mut output = Vec::new();
        let associations = self.associations.into_inner();
        let ambiguous = self.ambiguous.into_inner();
        if associations.len() != ambiguous.len() {
            return Err(ConfigComparisonError::SourceAssociationInvalid);
        }
        output
            .try_reserve_exact(associations.len())
            .map_err(|_| ConfigComparisonError::Allocation)?;
        for (index, association) in associations.into_iter().enumerate() {
            let selected = if ambiguous.get(index).copied() == Some(true) {
                unknown_association(DeclarationSourceUnknownReason::AmbiguousDeclaration)
            } else {
                match association {
                    Some(association) => association,
                    None => {
                        unknown_association(DeclarationSourceUnknownReason::DeclarationNotFound)
                    }
                }
            };
            output.push(selected);
        }
        Ok(output.into_boxed_slice())
    }
}

fn unknown_association(
    reason: DeclarationSourceUnknownReason,
) -> Arc<DeclarationSourceAssociation> {
    Arc::new(DeclarationSourceAssociation::SourceUnknown { reason })
}

pub(super) fn bind_source_associations<'a, 'preview, 'source>(
    input: DeclaredConfigPreviewInput<'a>,
    artifact: ArtifactFile<'a>,
    repository: &'a str,
    revision: &'a str,
    provenance: &[SourceProvenance<'source>],
    previews: &'preview [DeclaredConfigPreview],
) -> Result<Box<[Arc<DeclarationSourceAssociation>]>, ConfigComparisonError> {
    if !artifact_matches_input(input, artifact) {
        return Err(ConfigComparisonError::SourceBindingInputMismatch);
    }
    let provenance_index = ProvenanceIndex::new(provenance, repository, revision)?;
    let matcher = AssociationMatcher::new(input, previews)?;
    visit_source_declarations(
        input,
        artifact,
        repository,
        revision,
        provenance,
        &provenance_index,
        &matcher,
    )?;
    if matcher.failed.get() {
        return Err(ConfigComparisonError::SourceAssociationInvalid);
    }
    matcher.finish()
}

fn visit_source_declarations<'a, 'preview, 'source>(
    input: DeclaredConfigPreviewInput<'a>,
    artifact: ArtifactFile<'a>,
    repository: &'a str,
    revision: &'a str,
    provenance: &[SourceProvenance<'source>],
    provenance_index: &ProvenanceIndex<'source>,
    matcher: &AssociationMatcher<'preview, 'a>,
) -> Result<(), ConfigComparisonError> {
    match input {
        DeclaredConfigPreviewInput::CloudFormation(_) => {
            let selected = unique_provenance(
                provenance,
                repository,
                revision,
                artifact.path,
                SourceKind::CloudFormation,
            );
            visit_cloudformation_associations(artifact, repository, revision, selected, |row| {
                visit_cfn_association(row, SourceKind::CloudFormation, matcher, provenance_index);
            })
            .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
        }
        DeclaredConfigPreviewInput::Cdk { manifest, files } => {
            visit_cdk_associations(manifest, files, repository, revision, provenance, |row| {
                visit_cfn_association(row, SourceKind::Cdk, matcher, provenance_index);
            })
            .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
        }
        DeclaredConfigPreviewInput::Terraform(_) => {
            let selected = unique_provenance(
                provenance,
                repository,
                revision,
                artifact.path,
                SourceKind::Terraform,
            );
            visit_terraform_associations(artifact, repository, revision, selected, |row| {
                visit_terraform_association(row, SourceKind::Terraform, matcher, provenance_index);
            })
            .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
        }
        DeclaredConfigPreviewInput::OpenTofu(_) => {
            let selected = unique_provenance(
                provenance,
                repository,
                revision,
                artifact.path,
                SourceKind::OpenTofu,
            );
            visit_opentofu_associations(artifact, repository, revision, selected, |row| {
                visit_terraform_association(row, SourceKind::OpenTofu, matcher, provenance_index);
            })
            .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
        }
        DeclaredConfigPreviewInput::Pulumi(_) => {
            let selected = unique_provenance(
                provenance,
                repository,
                revision,
                artifact.path,
                SourceKind::Pulumi,
            );
            visit_pulumi_associations(artifact, repository, revision, selected, |row| {
                visit_pulumi_association(row, SourceKind::Pulumi, matcher, provenance_index);
            })
            .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
        }
    }
    Ok(())
}

fn visit_cfn_association<'declaration, 'path, 'source, 'preview, 'artifact>(
    association: DeclarationAssociation<'declaration, 'path, 'source, CfnDeclaration>,
    kind: SourceKind,
    matcher: &AssociationMatcher<'preview, 'artifact>,
    provenance: &ProvenanceIndex<'_>,
) {
    match association {
        DeclarationAssociation::SourceLinked(linked) => matcher.associate(
            cfn_key(linked.declaration(), linked.kind(), linked.source().path),
            Arc::new(DeclarationSourceAssociation::SourceLinked {
                source: ComparisonSource::from_key(linked.source(), linked.kind()),
            }),
            provenance.is_ambiguous(linked.kind(), linked.source().path),
        ),
        DeclarationAssociation::SourceUnknown {
            declaration,
            artifact_path,
        } => matcher.associate(
            cfn_key(declaration, kind, artifact_path),
            unknown_association(DeclarationSourceUnknownReason::ProvenanceUnbound),
            provenance.is_ambiguous(kind, artifact_path),
        ),
    }
}

fn visit_terraform_association<'declaration, 'path, 'source, 'preview, 'artifact>(
    association: DeclarationAssociation<'declaration, 'path, 'source, TfResource>,
    kind: SourceKind,
    matcher: &AssociationMatcher<'preview, 'artifact>,
    provenance: &ProvenanceIndex<'_>,
) {
    match association {
        DeclarationAssociation::SourceLinked(linked) => matcher.associate(
            terraform_key(linked.declaration(), linked.kind()),
            Arc::new(DeclarationSourceAssociation::SourceLinked {
                source: ComparisonSource::from_key(linked.source(), linked.kind()),
            }),
            provenance.is_ambiguous(linked.kind(), linked.source().path),
        ),
        DeclarationAssociation::SourceUnknown {
            declaration,
            artifact_path,
        } => matcher.associate(
            terraform_key(declaration, kind),
            unknown_association(DeclarationSourceUnknownReason::ProvenanceUnbound),
            provenance.is_ambiguous(kind, artifact_path),
        ),
    }
}

fn visit_pulumi_association<'declaration, 'path, 'source, 'preview, 'artifact>(
    association: DeclarationAssociation<'declaration, 'path, 'source, PulumiResource>,
    kind: SourceKind,
    matcher: &AssociationMatcher<'preview, 'artifact>,
    provenance: &ProvenanceIndex<'_>,
) {
    match association {
        DeclarationAssociation::SourceLinked(linked) => matcher.associate(
            pulumi_key(linked.declaration(), linked.kind()),
            Arc::new(DeclarationSourceAssociation::SourceLinked {
                source: ComparisonSource::from_key(linked.source(), linked.kind()),
            }),
            provenance.is_ambiguous(linked.kind(), linked.source().path),
        ),
        DeclarationAssociation::SourceUnknown {
            declaration,
            artifact_path,
        } => matcher.associate(
            pulumi_key(declaration, kind),
            unknown_association(DeclarationSourceUnknownReason::ProvenanceUnbound),
            provenance.is_ambiguous(kind, artifact_path),
        ),
    }
}

fn unique_provenance<'source, 'key>(
    provenance: &'source [SourceProvenance<'key>],
    repository: &str,
    revision: &str,
    path: &str,
    kind: SourceKind,
) -> Option<&'source SourceProvenance<'key>> {
    let mut matches = provenance.iter().filter(|source| {
        let key = source.key();
        key.repository == repository
            && key.revision == revision
            && key.path == path
            && source.kind() == kind
    });
    let source = matches.next()?;
    matches.next().is_none().then_some(source)
}

fn artifact_matches_input(
    input: DeclaredConfigPreviewInput<'_>,
    artifact: ArtifactFile<'_>,
) -> bool {
    match input {
        DeclaredConfigPreviewInput::CloudFormation(bytes)
        | DeclaredConfigPreviewInput::Terraform(bytes)
        | DeclaredConfigPreviewInput::OpenTofu(bytes)
        | DeclaredConfigPreviewInput::Pulumi(bytes) => bytes == artifact.bytes,
        DeclaredConfigPreviewInput::Cdk { manifest, files } => {
            files
                .iter()
                .filter(|file| file.path == artifact.path && file.bytes == artifact.bytes)
                .count()
                == 1
                && crate::iac::cdk_declarations::extract_declarations(manifest, files).is_ok_and(
                    |report| {
                        report.coverage()
                            == crate::iac::cdk_declarations::AssemblyCoverage::Complete
                    },
                )
        }
    }
}

fn preview_key<'preview, 'path>(
    input: DeclaredConfigPreviewInput<'path>,
    preview: &'preview DeclaredConfigPreview,
    stack_paths: Option<&[CdkStackPath<'preview, 'path>]>,
) -> Option<DeclarationKey<'preview, 'path>> {
    let (kind, id, artifact_path) = match input {
        DeclaredConfigPreviewInput::CloudFormation(_) => {
            (SourceKind::CloudFormation, preview.declaration_id(), None)
        }
        DeclaredConfigPreviewInput::Cdk { .. } => {
            let (stack_id, logical_id) = preview.declaration_id().rsplit_once('/')?;
            let entry = stack_paths?
                .binary_search_by(|entry| entry.stack_id.cmp(stack_id))
                .ok()
                .and_then(|index| stack_paths?.get(index))?;
            (SourceKind::Cdk, logical_id, Some(entry.path))
        }
        DeclaredConfigPreviewInput::Terraform(_) => {
            (SourceKind::Terraform, preview.declaration_id(), None)
        }
        DeclaredConfigPreviewInput::OpenTofu(_) => {
            (SourceKind::OpenTofu, preview.declaration_id(), None)
        }
        DeclaredConfigPreviewInput::Pulumi(_) => {
            (SourceKind::Pulumi, preview.declaration_id(), None)
        }
    };
    Some(DeclarationKey {
        kind,
        id,
        artifact_path,
        resource_type: preview.configuration().resource_type(),
        physical_id: preview.identity().resource_id(),
    })
}

fn cfn_key<'id, 'path>(
    declaration: &'id CfnDeclaration,
    kind: SourceKind,
    path: &'path str,
) -> DeclarationKey<'id, 'path> {
    DeclarationKey {
        kind,
        id: declaration.logical_id.as_str(),
        artifact_path: (kind == SourceKind::Cdk).then_some(path),
        resource_type: declaration.resource_type.as_str(),
        physical_id: declaration.physical_id.as_ref().map(|id| id.as_str()),
    }
}

fn terraform_key(declaration: &TfResource, kind: SourceKind) -> DeclarationKey<'_, '_> {
    DeclarationKey {
        kind,
        id: declaration.address(),
        artifact_path: None,
        resource_type: declaration.resource_type(),
        physical_id: declaration.id().map(String::as_str),
    }
}

fn pulumi_key(declaration: &PulumiResource, kind: SourceKind) -> DeclarationKey<'_, '_> {
    DeclarationKey {
        kind,
        id: declaration.urn().key(),
        artifact_path: None,
        resource_type: declaration.resource_type(),
        physical_id: declaration.id(),
    }
}

fn cdk_stack_paths<'preview, 'path>(
    input: DeclaredConfigPreviewInput<'path>,
    previews: &'preview [DeclaredConfigPreview],
) -> Result<Option<Vec<CdkStackPath<'preview, 'path>>>, ConfigComparisonError> {
    let DeclaredConfigPreviewInput::Cdk { manifest, files } = input else {
        return Ok(None);
    };
    let report = crate::iac::cdk_declarations::extract_declarations(manifest, files)
        .map_err(|_| ConfigComparisonError::SourceAssociationInvalid)?;
    if report.coverage() != crate::iac::cdk_declarations::AssemblyCoverage::Complete {
        return Err(ConfigComparisonError::SourceAssociationInvalid);
    }
    let mut stack_ids = Vec::new();
    stack_ids
        .try_reserve_exact(previews.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
    for preview in previews {
        if let Some((stack_id, _)) = preview.declaration_id().rsplit_once('/') {
            stack_ids.push(stack_id);
        }
    }
    stack_ids.sort_unstable();
    stack_ids.dedup();
    let mut paths: Vec<CdkStackPath<'preview, 'path>> = Vec::new();
    paths
        .try_reserve_exact(stack_ids.len())
        .map_err(|_| ConfigComparisonError::Allocation)?;
    for declaration in report.declarations() {
        let Ok(stack_index) =
            stack_ids.binary_search_by(|stack_id| (*stack_id).cmp(declaration.artifact_id))
        else {
            continue;
        };
        let Some(stack_id) = stack_ids.get(stack_index).copied() else {
            return Err(ConfigComparisonError::SourceAssociationInvalid);
        };
        let Some(path) = input_artifact_path(files, declaration.template_path) else {
            return Err(ConfigComparisonError::SourceAssociationInvalid);
        };
        match paths.binary_search_by(|entry| entry.stack_id.cmp(stack_id)) {
            Ok(path_index)
                if paths
                    .get(path_index)
                    .is_some_and(|entry| entry.path != path) =>
            {
                return Err(ConfigComparisonError::SourceAssociationInvalid);
            }
            Ok(_) => {}
            Err(path_index) => paths.insert(path_index, CdkStackPath { stack_id, path }),
        }
    }
    Ok(Some(paths))
}

fn keys_equal(left: &DeclarationKey<'_, '_>, right: &DeclarationKey<'_, '_>) -> bool {
    left.kind == right.kind
        && left.id == right.id
        && left.artifact_path == right.artifact_path
        && left.resource_type == right.resource_type
        && left.physical_id == right.physical_id
}

fn key_order(left: &DeclarationKey<'_, '_>, right: &DeclarationKey<'_, '_>) -> Ordering {
    left.id
        .cmp(right.id)
        .then_with(|| kind_order(left.kind).cmp(&kind_order(right.kind)))
        .then_with(|| left.artifact_path.cmp(&right.artifact_path))
        .then_with(|| left.resource_type.cmp(right.resource_type))
        .then_with(|| left.physical_id.cmp(&right.physical_id))
}

fn kind_order(kind: SourceKind) -> u8 {
    match kind {
        SourceKind::CloudFormation => 0,
        SourceKind::Cdk => 1,
        SourceKind::Terraform => 2,
        SourceKind::OpenTofu => 3,
        SourceKind::Pulumi => 4,
    }
}
