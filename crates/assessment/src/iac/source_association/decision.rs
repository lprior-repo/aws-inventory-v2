#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{ArtifactDeclaration, DeclarationAssociation, SourceKind, SourceLinkedDeclaration};
use crate::iac::git_source::{SourceKey, SourceProvenance};

#[cfg(inventory_verus)]
#[path = "proofs.rs"]
mod proofs;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == proofs::source_identity_matches(*expected, expected_kind, *actual, actual_kind),
))]
fn matches_source_identity(
    expected: &SourceKey<'_>,
    expected_kind: SourceKind,
    actual: &SourceKey<'_>,
    actual_kind: SourceKind,
) -> bool {
    expected.repository == actual.repository
        && expected.revision == actual.revision
        && expected.path == actual.path
        && match expected_kind {
            SourceKind::CloudFormation => matches!(actual_kind, SourceKind::CloudFormation),
            SourceKind::Cdk => matches!(actual_kind, SourceKind::Cdk),
            SourceKind::Terraform => matches!(actual_kind, SourceKind::Terraform),
            SourceKind::OpenTofu => matches!(actual_kind, SourceKind::OpenTofu),
            SourceKind::Pulumi => matches!(actual_kind, SourceKind::Pulumi),
        }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn association_matches<'declaration, 'path, 'source, D>(
        result: DeclarationAssociation<'declaration, 'path, 'source, D>,
        artifact: ArtifactDeclaration<'declaration, 'path, D>,
        provenance: Option<&SourceProvenance<'source>>,
    ) -> bool {
        match provenance {
            None => match result {
                DeclarationAssociation::SourceLinked(_) => false,
                DeclarationAssociation::SourceUnknown {
                    declaration: found,
                    artifact_path,
                } => found == artifact.payload().0 && artifact_path@ == artifact.payload().1.path@,
            },
            Some(source) => {
                if proofs::source_identity_matches(
                    artifact.payload().1,
                    artifact.payload().2,
                    source.identity().0,
                    source.identity().1,
                ) {
                    match result {
                        DeclarationAssociation::SourceLinked(linked) => {
                            linked.payload().0 == artifact.payload().0
                                && linked.payload().1 == source.identity().0
                                && linked.payload().2 == source.identity().1
                        }
                        DeclarationAssociation::SourceUnknown { .. } => false,
                    }
                } else {
                    match result {
                        DeclarationAssociation::SourceLinked(_) => false,
                        DeclarationAssociation::SourceUnknown {
                            declaration: found,
                            artifact_path,
                        } => found == artifact.payload().0 && artifact_path@ == artifact.payload().1.path@,
                    }
                }
            }
        }
    }

    pub(crate) closed spec fn selected_matches<'declaration, 'path, 'source, D>(
        result: DeclarationAssociation<'declaration, 'path, 'source, D>,
        artifact: ArtifactDeclaration<'declaration, 'path, D>,
        selected: Result<SourceProvenance<'source>, &'path str>,
    ) -> bool {
        match selected {
            Ok(source) => match result {
                DeclarationAssociation::SourceLinked(linked) => {
                    linked.payload().0 == artifact.payload().0
                        && linked.payload().1 == source.identity().0
                        && linked.payload().2 == source.identity().1
                }
                DeclarationAssociation::SourceUnknown { .. } => false,
            },
            Err(artifact_path) => match result {
                DeclarationAssociation::SourceLinked(_) => false,
                DeclarationAssociation::SourceUnknown {
                    declaration: found,
                    artifact_path: found_path,
                } => found == artifact.payload().0 && found_path@ == artifact_path@,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok <==> provenance is Some
        && proofs::source_identity_matches(
            artifact.payload().1,
            artifact.payload().2,
            provenance->Some_0.identity().0,
            provenance->Some_0.identity().1,
        ),
    match provenance {
        None => result is Err && result->Err_0@ == artifact.payload().1.path@,
        Some(source) =>
            if proofs::source_identity_matches(
                artifact.payload().1,
                artifact.payload().2,
                source.identity().0,
                source.identity().1,
            ) {
                result is Ok
                    && proofs::source_identity_matches(
                        result->Ok_0.identity().0,
                        result->Ok_0.identity().1,
                        source.identity().0,
                        source.identity().1,
                    )
                    && result == Ok(*source)
            } else {
                result is Err && result->Err_0@ == artifact.payload().1.path@
            },
    },
))]
fn select<'path, 'source, D>(
    artifact: &ArtifactDeclaration<'_, 'path, D>,
    provenance: Option<&SourceProvenance<'source>>,
) -> Result<SourceProvenance<'source>, &'path str> {
    match provenance {
        Some(source)
            if matches_source_identity(
                &artifact.key(),
                artifact.kind(),
                &source.key(),
                source.kind(),
            ) =>
        {
            Ok(*source)
        }
        Some(_) | None => Err(artifact.key().path),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    selected_matches(result, artifact, *selected),
))]
pub(crate) fn associate_selected<'declaration, 'path, 'source, D>(
    artifact: ArtifactDeclaration<'declaration, 'path, D>,
    selected: &Result<SourceProvenance<'source>, &'path str>,
) -> DeclarationAssociation<'declaration, 'path, 'source, D> {
    match selected {
        Ok(source) => DeclarationAssociation::SourceLinked(SourceLinkedDeclaration {
            declaration: artifact.declaration(),
            source: source.key(),
            kind: source.kind(),
        }),
        Err(artifact_path) => DeclarationAssociation::SourceUnknown {
            declaration: artifact.declaration(),
            artifact_path,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is SourceLinked) <==> (provenance is Some
        && proofs::source_identity_matches(
            artifact.payload().1,
            artifact.payload().2,
            provenance->Some_0.identity().0,
            provenance->Some_0.identity().1,
        )),
    association_matches(result, artifact, provenance),
))]
pub(crate) fn associate<'declaration, 'path, 'source, D>(
    artifact: ArtifactDeclaration<'declaration, 'path, D>,
    provenance: Option<&SourceProvenance<'source>>,
) -> DeclarationAssociation<'declaration, 'path, 'source, D> {
    let selected = select(&artifact, provenance);
    associate_selected(artifact, &selected)
}
