#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::git_source::{SourceKey, SourceKind, SourceProvenance};

mod decision;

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
    decision::association_matches(result, declaration, expected, declaration_kind, provenance),
))]
pub fn associate_declaration<'declaration, 'path, 'source, D>(
    declaration: &'declaration D,
    expected: SourceKey<'path>,
    declaration_kind: SourceKind,
    provenance: Option<&SourceProvenance<'source>>,
) -> DeclarationAssociation<'declaration, 'path, 'source, D> {
    decision::associate(declaration, expected, declaration_kind, provenance)
}

pub fn associate_declarations<'a, D>(
    declarations: &'a [D],
    expected: SourceKey<'a>,
    declaration_kind: SourceKind,
    provenance: Option<&SourceProvenance<'a>>,
) -> impl Iterator<Item = DeclarationAssociation<'a, 'a, 'a, D>> + 'a {
    let selected = decision::select(expected, declaration_kind, provenance);
    declarations
        .iter()
        .map(move |declaration| decision::associate_selected(declaration, selected))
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
