use super::git_source::{SourceKey, SourceKind, SourceProvenance};

mod decision;

#[derive(Debug, PartialEq, Eq)]
pub struct SourceLinkedDeclaration<'declaration, 'source, D> {
    pub declaration: &'declaration D,
    pub source: SourceKey<'source>,
    pub kind: SourceKind,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeclarationAssociation<'declaration, 'path, 'source, D> {
    SourceLinked(SourceLinkedDeclaration<'declaration, 'source, D>),
    SourceUnknown {
        declaration: &'declaration D,
        artifact_path: &'path str,
    },
}

pub fn associate_declaration<'declaration, 'path, 'source, D>(
    declaration: &'declaration D,
    artifact_path: &'path str,
    declaration_kind: SourceKind,
    provenance: Option<&SourceProvenance<'source>>,
) -> DeclarationAssociation<'declaration, 'path, 'source, D> {
    let source = provenance.map(SourceProvenance::key);
    let exact_path = source.is_some_and(|key| key.path == artifact_path);
    let source_present = source.is_some();
    let exact_kind = provenance.is_some_and(|record| record.kind() == declaration_kind);

    match (
        decision::resolve(exact_path, source_present, exact_kind),
        source,
    ) {
        (decision::Outcome::SourceLinked, Some(source)) => {
            DeclarationAssociation::SourceLinked(SourceLinkedDeclaration {
                declaration,
                source,
                kind: declaration_kind,
            })
        }
        _ => DeclarationAssociation::SourceUnknown {
            declaration,
            artifact_path,
        },
    }
}

pub fn associate_declarations<'a, D>(
    declarations: &'a [D],
    artifact_path: &'a str,
    declaration_kind: SourceKind,
    provenance: Option<&'a SourceProvenance<'a>>,
) -> impl Iterator<Item = DeclarationAssociation<'a, 'a, 'a, D>> + 'a {
    declarations.iter().map(move |declaration| {
        associate_declaration(declaration, artifact_path, declaration_kind, provenance)
    })
}

#[cfg(kani)]
mod verification {
    use super::{DeclarationAssociation, associate_declaration};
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
        let revision_b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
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
            "iac/main.tf",
            SourceKind::Terraform,
            Some(&first_source),
        );
        let second = associate_declaration(
            &declaration,
            "iac/main.tf",
            SourceKind::Terraform,
            Some(&second_source),
        );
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
        assert_eq!(first_key.path, "iac/main.tf");
        assert_eq!(second_key.path, "iac/main.tf");
        assert_ne!(first_key.revision, second_key.revision);
        assert_ne!(first_key, second_key);
        kani::cover!(reverse_revisions);
        kani::cover!(!reverse_revisions);
    }

    #[kani::proof]
    #[kani::unwind(72)]
    fn exact_path_and_source_kind_are_required_and_rejection_is_unknown() {
        let selected: u8 = kani::any();
        let Some(source) = provenance(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            SourceKind::Terraform,
        ) else {
            assert!(false);
            return;
        };
        let declaration = "db-prod-resource";
        let (path, kind, supplied) = match selected {
            0 => ("iac/main.tf", SourceKind::Terraform, true),
            1 => ("iac/main.tg", SourceKind::Terraform, true),
            2 => ("../main.tf", SourceKind::Terraform, true),
            3 => ("iac/main.tf", SourceKind::OpenTofu, true),
            _ => ("iac/main.tf", SourceKind::Terraform, false),
        };
        let result = associate_declaration(&declaration, path, kind, supplied.then_some(&source));

        if selected == 0 {
            assert!(matches!(
                &result,
                DeclarationAssociation::SourceLinked(linked)
                    if linked.source.path == "iac/main.tf"
                        && linked.source.revision == "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                        && linked.kind == SourceKind::Terraform
            ));
            kani::cover!(matches!(&result, DeclarationAssociation::SourceLinked(_)));
        } else {
            assert!(matches!(
                &result,
                DeclarationAssociation::SourceUnknown {
                    declaration: found,
                    artifact_path
                } if core::ptr::eq(found, &declaration) && artifact_path == path
            ));
            kani::cover!(matches!(
                &result,
                DeclarationAssociation::SourceUnknown { .. }
            ));
        }
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected == 3);
        kani::cover!(selected > 3);
    }

    #[kani::proof]
    #[kani::unwind(72)]
    fn provenance_revision_bounds_accept_exact_limits_and_reject_adjacent_values() {
        let selected: u8 = kani::any();
        let revision_39 = "a".repeat(39);
        let revision_40 = "a".repeat(40);
        let revision_41 = "a".repeat(41);
        let revision_63 = "b".repeat(63);
        let revision_64 = "b".repeat(64);
        let revision_65 = "b".repeat(65);
        let revision = match selected {
            0 => revision_39.as_str(),
            1 => revision_40.as_str(),
            2 => revision_41.as_str(),
            3 => revision_63.as_str(),
            4 => revision_64.as_str(),
            5 => revision_65.as_str(),
            _ => "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        };
        let parsed = parse_source_provenance(
            "https://example.com/inventory",
            revision,
            "iac/main.tf",
            SourceKind::Terraform,
        );
        match selected {
            1 | 4 => {
                let accepted = match &parsed {
                    Ok(source) => source,
                    Err(_) => {
                        assert!(false);
                        return;
                    }
                };
                assert_eq!(accepted.key().revision, revision);
                kani::cover!(parsed.is_ok());
            }
            _ => {
                assert_eq!(&parsed, &Err(ProvenanceError::InvalidRevision));
                kani::cover!(parsed.is_err());
            }
        }
        kani::cover!(selected == 0);
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected == 3);
        kani::cover!(selected == 4);
        kani::cover!(selected == 5);
        kani::cover!(selected > 5);
    }
}
