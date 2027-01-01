#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use inventory_assessment::iac::cdk_assembly::{ArtifactFile, declared_stacks};
use inventory_assessment::iac::cdk_declarations::{AssemblyCoverage, extract_declarations};
use inventory_assessment::iac::cloudformation_resources::TemplateError;
use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreviewInput, DeclaredPropertyValue, DeclaredValue, UnknownReason,
    preview_declared_configurations,
};
use inventory_assessment::iac::git_source::{
    ProvenanceError, SourceKey, SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::pulumi_export::{PulumiError, parse_pulumi_export};
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, visit_cdk_associations, visit_cloudformation_associations,
    visit_opentofu_associations, visit_pulumi_associations, visit_terraform_associations,
};
use inventory_assessment::iac::terraform_state::{TfCapturedState, TfResource, TfResourceLookup};
use proptest::prelude::*;

#[path = "aii12/cdk_consumer.rs"]
mod cdk_consumer;

const REPOSITORY: &str = "https://example.com/inventory";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TEMPLATE: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
const EXPECTED: &[(&str, &str)] = &[("Bucket", "AWS::S3::Bucket")];

fn source<'a>(
    repository: &'a str,
    revision: &'a str,
    path: &'a str,
    kind: SourceKind,
) -> Result<SourceProvenance<'a>, ProvenanceError> {
    parse_source_provenance(repository, revision, path, kind)
}

#[test]
fn cdk_associations_reject_excessive_provenance_before_publishing() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.json"}}}}"#;
    let path = "templates/app.json";
    let files = [ArtifactFile {
        path,
        bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
    }];
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let exact = source(REPOSITORY, revision, path, SourceKind::Cdk)?;
    let accepted = vec![exact; 4096];
    let mut visits = 0;

    let report = visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &accepted,
        |association| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("matching provenance at the entry bound was not linked");
            };
            assert_eq!(linked.declaration().logical_id.as_str(), "Bucket");
            assert_eq!(linked.source().path, path);
            visits += 1;
        },
    )?;
    assert_eq!(report.coverage(), AssemblyCoverage::Complete);
    assert_eq!(visits, 1);

    let excessive = vec![exact; 4097];
    visits = 0;
    assert_eq!(
        visit_cdk_associations(manifest, &files, REPOSITORY, revision, &excessive, |_| {
            visits += 1
        },),
        Err(inventory_assessment::iac::cdk_assembly::AssemblyError::LimitExceeded),
    );
    assert_eq!(visits, 0);
    Ok(())
}

#[test]
fn cdk_associations_ignore_unrelated_provenance_beyond_the_file_count() -> Result<(), Box<dyn Error>>
{
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.json"}}}}"#;
    let path = "templates/app.json";
    let oversized = "x".repeat(inventory_assessment::iac::git_source::MAX_ARTIFACT_PATH_BYTES + 1);
    let files = [
        ArtifactFile {
            path: &oversized,
            bytes: b"not a template",
        },
        ArtifactFile {
            path,
            bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
        },
    ];
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let exact = source(REPOSITORY, revision, path, SourceKind::Cdk)?;
    let unrelated = [
        source(
            REPOSITORY,
            revision,
            "templates/other-a.json",
            SourceKind::Cdk,
        )?,
        source(
            REPOSITORY,
            revision,
            "templates/other-b.json",
            SourceKind::Cdk,
        )?,
        exact,
    ];
    let mut visits = 0;

    let report = visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &unrelated,
        |association| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("exact provenance after unrelated entries was not linked");
            };
            assert_eq!(linked.declaration().logical_id.as_str(), "Bucket");
            assert_eq!(linked.source().path, path);
            assert_eq!(linked.kind(), SourceKind::Cdk);
            visits += 1;
        },
    )?;

    assert_eq!(report.coverage(), AssemblyCoverage::Complete);
    assert_eq!(visits, 1);
    Ok(())
}

#[test]
fn cdk_partial_report_does_not_publish_healthy_sibling_associations() -> Result<(), Box<dyn Error>>
{
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.json"}},"Db":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/db.json"}}}}"#;
    let app_path = "templates/app.json";
    let files = [
        ArtifactFile {
            path: app_path,
            bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
        },
        ArtifactFile {
            path: "templates/db.json",
            bytes: b"{",
        },
    ];
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let exact = source(REPOSITORY, revision, app_path, SourceKind::Cdk)?;
    let mut visits = 0;

    let report = visit_cdk_associations(manifest, &files, REPOSITORY, revision, &[exact], |_| {
        visits += 1
    })?;

    assert_eq!(report.coverage(), AssemblyCoverage::Partial);
    assert_eq!(report.declarations().count(), 1);
    assert_eq!(visits, 0);
    Ok(())
}

#[test]
fn cdk_associations_link_each_manifest_template_by_its_exact_path() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.json"}},"Db":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/db.json"}}}}"#;
    let app_path = "templates/app.json";
    let db_path = "templates/db.json";
    let files = [
        ArtifactFile {
            path: "app.json",
            bytes: br#"{"Resources":{"Wrong":{"Type":"AWS::S3::Bucket"}}}"#,
        },
        ArtifactFile {
            path: app_path,
            bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
        },
        ArtifactFile {
            path: db_path,
            bytes: br#"{"Resources":{"Queue":{"Type":"AWS::SQS::Queue"}}}"#,
        },
    ];
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let app = source(REPOSITORY, revision, app_path, SourceKind::Cdk)?;
    let db = source(REPOSITORY, revision, db_path, SourceKind::Cdk)?;
    let mut app_seen = false;
    let mut db_seen = false;

    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[db, app],
        |association| match association {
            DeclarationAssociation::SourceLinked(linked) => {
                let (seen, path, logical_id, resource_type) =
                    match linked.declaration().logical_id.as_str() {
                        "Bucket" => (&mut app_seen, app_path, "Bucket", "AWS::S3::Bucket"),
                        "Queue" => (&mut db_seen, db_path, "Queue", "AWS::SQS::Queue"),
                        other => panic!("unexpected CDK declaration {other}"),
                    };
                assert!(!*seen);
                *seen = true;
                assert_eq!(linked.declaration().logical_id.as_str(), logical_id);
                assert_eq!(linked.declaration().resource_type.as_str(), resource_type);
                assert_eq!(linked.source().path, path);
                assert_eq!(linked.source().repository, REPOSITORY);
                assert_eq!(linked.source().revision, revision);
                assert_eq!(linked.kind(), SourceKind::Cdk);
            }
            DeclarationAssociation::SourceUnknown { .. } => {
                panic!("exact per-template provenance was not linked");
            }
        },
    )?;
    assert!(app_seen && db_seen);

    let unrelated_db = source(
        REPOSITORY,
        revision,
        "templates/other.json",
        SourceKind::Cdk,
    )?;
    app_seen = false;
    db_seen = false;
    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[unrelated_db, app],
        |association| match association {
            DeclarationAssociation::SourceLinked(linked) => {
                assert_eq!(linked.declaration().logical_id.as_str(), "Bucket");
                assert_eq!(linked.source().path, app_path);
                app_seen = true;
            }
            DeclarationAssociation::SourceUnknown {
                declaration,
                artifact_path,
            } => {
                assert_eq!(declaration.logical_id.as_str(), "Queue");
                assert_eq!(artifact_path, db_path);
                db_seen = true;
            }
        },
    )?;
    assert!(app_seen && db_seen);

    app_seen = false;
    db_seen = false;
    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[app, db],
        |association| match association {
            DeclarationAssociation::SourceLinked(linked) => {
                match linked.declaration().logical_id.as_str() {
                    "Bucket" => {
                        assert_eq!(linked.source().path, app_path);
                        app_seen = true;
                    }
                    "Queue" => {
                        assert_eq!(linked.source().path, db_path);
                        db_seen = true;
                    }
                    other => panic!("unexpected CDK declaration {other}"),
                }
            }
            DeclarationAssociation::SourceUnknown { .. } => {
                panic!("exact provenance did not recover after the unmatched template");
            }
        },
    )?;
    assert!(app_seen && db_seen);
    Ok(())
}

fn assert_associations<'artifact, 'source>(
    template: &[u8],
    artifact_key: SourceKey<'artifact>,
    provenance: Option<&SourceProvenance<'source>>,
    expected: &[(&str, &str)],
    linked: bool,
) -> Result<(), Box<dyn Error>> {
    let mut expected_iter = expected.iter().copied();
    let artifact_file = ArtifactFile {
        path: artifact_key.path,
        bytes: template,
    };
    visit_cloudformation_associations(
        artifact_file,
        artifact_key.repository,
        artifact_key.revision,
        provenance,
        |association| {
            let (logical_id, resource_type) = expected_iter.next().expect("unexpected declaration");
            match association {
                DeclarationAssociation::SourceLinked(linked_declaration) if linked => {
                    let declaration = linked_declaration.declaration();
                    assert_eq!(declaration.logical_id.as_str(), logical_id);
                    assert_eq!(declaration.resource_type.as_str(), resource_type);
                    assert_eq!(linked_declaration.source(), artifact_key);
                    assert_eq!(linked_declaration.kind(), SourceKind::CloudFormation);
                }
                DeclarationAssociation::SourceUnknown {
                    declaration,
                    artifact_path,
                } if !linked => {
                    assert_eq!(declaration.logical_id.as_str(), logical_id);
                    assert_eq!(declaration.resource_type.as_str(), resource_type);
                    assert_eq!(artifact_path, artifact_key.path);
                }
                _ => panic!("association had the wrong source status"),
            }
        },
    )?;
    assert!(expected_iter.next().is_none(), "missing declaration");
    Ok(())
}

#[test]
fn cloudformation_public_boundary_links_exact_provenance_and_recovers_after_rejection()
-> Result<(), Box<dyn Error>> {
    let revision = REVISION;
    let path = "templates/storage.json";
    let exact = source(REPOSITORY, revision, path, SourceKind::CloudFormation)?;
    let artifact = exact.key();

    assert_associations(TEMPLATE, artifact, Some(&exact), EXPECTED, true)?;

    let wrong_path = source(
        REPOSITORY,
        revision,
        "templates/other.json",
        SourceKind::CloudFormation,
    )?;
    assert_associations(TEMPLATE, artifact, Some(&wrong_path), EXPECTED, false)?;

    let wrong_repository = source(
        "https://example.com/other",
        revision,
        path,
        SourceKind::CloudFormation,
    )?;
    assert_associations(TEMPLATE, artifact, Some(&wrong_repository), EXPECTED, false)?;

    let wrong_revision = source(
        REPOSITORY,
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        path,
        SourceKind::CloudFormation,
    )?;
    assert_associations(TEMPLATE, artifact, Some(&wrong_revision), EXPECTED, false)?;

    let wrong_kind = source(REPOSITORY, revision, path, SourceKind::Terraform)?;
    assert_associations(TEMPLATE, artifact, Some(&wrong_kind), EXPECTED, false)?;
    assert_associations(TEMPLATE, artifact, None, EXPECTED, false)?;
    assert_associations(TEMPLATE, artifact, Some(&exact), EXPECTED, true)?;
    Ok(())
}

#[test]
fn cloudformation_visitor_rejects_root_transform_without_visiting_and_recovers()
-> Result<(), Box<dyn Error>> {
    let revision = REVISION;
    let path = "templates/storage.json";
    let provenance = source(REPOSITORY, revision, path, SourceKind::CloudFormation)?;
    let artifact_key = provenance.key();
    let unsupported: [&[u8]; 3] = [
        br#"{"Transform":"Macro","Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
        br#"{"Fn::Sub":"${Name}","Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
        br#"{"Ref":"Target","Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
    ];
    assert_associations(TEMPLATE, artifact_key, Some(&provenance), EXPECTED, true)?;
    for bytes in unsupported {
        let mut visits = 0;
        assert_eq!(
            visit_cloudformation_associations(
                ArtifactFile { path, bytes },
                REPOSITORY,
                revision,
                Some(&provenance),
                |_| visits += 1,
            ),
            Err(TemplateError::UnsupportedRootIntrinsic),
        );
        assert_eq!(visits, 0);
        assert_associations(TEMPLATE, artifact_key, Some(&provenance), EXPECTED, true)?;
    }
    Ok(())
}

#[test]
fn same_artifact_path_at_adjacent_revisions_is_distinct_at_40_and_64_digits()
-> Result<(), Box<dyn Error>> {
    for (first, second) in [
        (
            "0123456789abcdef0123456789abcdef01234567",
            "0123456789abcdef0123456789abcdef01234568",
        ),
        (
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdee",
        ),
    ] {
        let path = "infra/main.tf";
        let first_source = source(REPOSITORY, first, path, SourceKind::CloudFormation)?;
        let second_source = source(REPOSITORY, second, path, SourceKind::CloudFormation)?;
        assert_eq!(first_source.key().path, second_source.key().path);
        assert_ne!(first_source.key().revision, second_source.key().revision);

        for (exact, stale) in [
            (&first_source, &second_source),
            (&second_source, &first_source),
        ] {
            assert_associations(TEMPLATE, exact.key(), Some(exact), EXPECTED, true)?;
            assert_associations(TEMPLATE, exact.key(), Some(stale), EXPECTED, false)?;
            assert_associations(TEMPLATE, exact.key(), Some(exact), EXPECTED, true)?;
        }
    }
    Ok(())
}

#[test]
fn equal_source_identity_text_matches_across_distinct_allocations() -> Result<(), Box<dyn Error>> {
    let expected_repository = String::from(REPOSITORY);
    let actual_repository = expected_repository.clone();
    let expected_revision = String::from("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let actual_revision = expected_revision.clone();
    let expected_path = String::from("infra/main.tf");
    let actual_path = expected_path.clone();
    let expected = SourceKey {
        repository: &expected_repository,
        revision: &expected_revision,
        path: &expected_path,
    };
    let provenance = parse_source_provenance(
        &actual_repository,
        &actual_revision,
        &actual_path,
        SourceKind::CloudFormation,
    )?;
    assert_ne!(
        expected.repository.as_ptr(),
        provenance.key().repository.as_ptr()
    );
    assert_ne!(
        expected.revision.as_ptr(),
        provenance.key().revision.as_ptr()
    );
    assert_ne!(expected.path.as_ptr(), provenance.key().path.as_ptr());

    assert_associations(TEMPLATE, expected, Some(&provenance), EXPECTED, true)?;
    Ok(())
}

#[test]
fn invalid_provenance_is_unknown_and_does_not_poison_the_next_visit() -> Result<(), Box<dyn Error>>
{
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let path = "infra.yml";
    let exact = source(REPOSITORY, revision, path, SourceKind::CloudFormation)?;
    let artifact = exact.key();
    assert_associations(TEMPLATE, artifact, Some(&exact), EXPECTED, true)?;

    for invalid in [
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "main",
    ] {
        assert!(source(REPOSITORY, invalid, path, SourceKind::CloudFormation).is_err());
        assert_associations(TEMPLATE, artifact, None, EXPECTED, false)?;
        assert_associations(TEMPLATE, artifact, Some(&exact), EXPECTED, true)?;
    }
    Ok(())
}

#[test]
fn cdk_manifest_and_declaration_reports_retain_exact_artifact_identity()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/storage.json"}}}}"#;
    let path = "templates/storage.json";
    let files = [
        ArtifactFile {
            path: "app.json",
            bytes: br#"{"Resources":{"Guessed":{"Type":"AWS::S3::Bucket"}}}"#,
        },
        ArtifactFile {
            path: "storage.json",
            bytes: br#"{"Resources":{"Decoy":{"Type":"AWS::S3::Bucket"}}}"#,
        },
        ArtifactFile {
            path,
            bytes: TEMPLATE,
        },
    ];
    let stacks = declared_stacks(manifest, &files)?;
    let [stack] = stacks.as_ref() else {
        return Err("expected one declared stack".into());
    };
    assert_eq!(stack.artifact.artifact_id.as_str(), "App");
    assert_eq!(stack.artifact.template_path.as_str(), path);
    assert_eq!(stack.resources.len(), 1);
    assert_eq!(stack.resources[0].logical_id.as_str(), "Bucket");

    let declarations = extract_declarations(manifest, &files)?;
    let declaration = declarations
        .declarations()
        .next()
        .ok_or("missing declaration")?;
    assert_eq!(declaration.artifact_id, "App");
    assert_eq!(declaration.template_path, path);
    assert_eq!(declaration.resource.logical_id.as_str(), "Bucket");
    Ok(())
}

#[test]
fn terraform_and_opentofu_captures_preserve_resource_identity() -> Result<(), Box<dyn Error>> {
    for (provider, address, id) in [
        (
            "registry.terraform.io/hashicorp/aws",
            "aws_instance.web",
            "i-0123456789abcdef0",
        ),
        (
            "registry.opentofu.org/hashicorp/aws",
            "aws_s3_bucket.artifacts",
            "bucket-123",
        ),
    ] {
        let state = format!(
            r#"{{"version":4,"serial":2,"lineage":"capture","resources":[{{"mode":"managed","type":"{}","name":"{}","provider":"provider[\"{}\"]","instances":[{{"attributes":{{"id":"{}"}}}}]}}]}}"#,
            address.split('.').next().ok_or("missing resource type")?,
            address.split('.').nth(1).ok_or("missing resource name")?,
            provider,
            id,
        );
        let captured = TfCapturedState::parse(state.as_bytes())?;
        let resource = match captured.lookup_resource(address) {
            TfResourceLookup::Managed(resource) => resource,
            TfResourceLookup::DataSource(_) | TfResourceLookup::Absent => {
                return Err("captured resource was not managed".into());
            }
        };
        assert_eq!(resource.address(), address);
        assert_eq!(resource.id().map(String::as_str), Some(id));

        let kind = if provider.starts_with("registry.opentofu.org/") {
            SourceKind::OpenTofu
        } else {
            SourceKind::Terraform
        };
        let artifact_key = SourceKey {
            repository: REPOSITORY,
            revision: REVISION,
            path: "captures/terraform.tfstate",
        };
        let exact = source(
            artifact_key.repository,
            artifact_key.revision,
            artifact_key.path,
            kind,
        )?;
        let artifact_file = ArtifactFile {
            path: artifact_key.path,
            bytes: state.as_bytes(),
        };
        let mut exact_visits = 0;
        let mut visit_exact = |association: DeclarationAssociation<'_, '_, '_, TfResource>| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("exact state provenance did not link the parsed declaration");
            };
            assert_eq!(linked.source(), artifact_key);
            assert_eq!(linked.kind(), kind);
            assert_eq!(linked.declaration(), resource);
            assert_eq!(linked.declaration().address(), address);
            assert_eq!(linked.declaration().id().map(String::as_str), Some(id));
            exact_visits += 1;
        };
        match kind {
            SourceKind::Terraform => visit_terraform_associations(
                artifact_file,
                REPOSITORY,
                REVISION,
                Some(&exact),
                &mut visit_exact,
            )?,
            SourceKind::OpenTofu => visit_opentofu_associations(
                artifact_file,
                REPOSITORY,
                REVISION,
                Some(&exact),
                &mut visit_exact,
            )?,
            SourceKind::CloudFormation | SourceKind::Cdk | SourceKind::Pulumi => {
                return Err("unexpected state source kind".into());
            }
        }
        assert_eq!(exact_visits, 1);

        let wrong_kind = if kind == SourceKind::Terraform {
            SourceKind::OpenTofu
        } else {
            SourceKind::Terraform
        };
        let mismatched_sources = [
            source(
                "https://example.com/other",
                REVISION,
                artifact_key.path,
                kind,
            )?,
            source(
                REPOSITORY,
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                artifact_key.path,
                kind,
            )?,
            source(REPOSITORY, REVISION, artifact_key.path, wrong_kind)?,
            source(REPOSITORY, REVISION, "captures/unrelated.tfstate", kind)?,
        ];
        for mismatched in &mismatched_sources {
            let mut rejected_visits = 0;
            let mut visit_rejected =
                |association: DeclarationAssociation<'_, '_, '_, TfResource>| {
                    let DeclarationAssociation::SourceUnknown {
                        declaration,
                        artifact_path,
                    } = association
                    else {
                        panic!("unmatched state provenance linked a declaration");
                    };
                    assert_eq!(declaration, resource);
                    assert_eq!(artifact_path, artifact_key.path);
                    rejected_visits += 1;
                };
            match kind {
                SourceKind::Terraform => visit_terraform_associations(
                    artifact_file,
                    REPOSITORY,
                    REVISION,
                    Some(mismatched),
                    &mut visit_rejected,
                )?,
                SourceKind::OpenTofu => visit_opentofu_associations(
                    artifact_file,
                    REPOSITORY,
                    REVISION,
                    Some(mismatched),
                    &mut visit_rejected,
                )?,
                SourceKind::CloudFormation | SourceKind::Cdk | SourceKind::Pulumi => {
                    return Err("unexpected state source kind".into());
                }
            }
            assert_eq!(rejected_visits, 1);

            let mut recovered_visits = 0;
            let mut visit_recovered =
                |association: DeclarationAssociation<'_, '_, '_, TfResource>| {
                    let DeclarationAssociation::SourceLinked(linked) = association else {
                        panic!("exact state provenance did not recover after rejection");
                    };
                    assert_eq!(linked.declaration(), resource);
                    assert_eq!(linked.source(), artifact_key);
                    assert_eq!(linked.kind(), kind);
                    recovered_visits += 1;
                };
            match kind {
                SourceKind::Terraform => visit_terraform_associations(
                    artifact_file,
                    REPOSITORY,
                    REVISION,
                    Some(&exact),
                    &mut visit_recovered,
                )?,
                SourceKind::OpenTofu => visit_opentofu_associations(
                    artifact_file,
                    REPOSITORY,
                    REVISION,
                    Some(&exact),
                    &mut visit_recovered,
                )?,
                SourceKind::CloudFormation | SourceKind::Cdk | SourceKind::Pulumi => {
                    return Err("unexpected state source kind".into());
                }
            }
            assert_eq!(recovered_visits, 1);
        }
        let mut unknown_visits = 0;
        let mut visit_unknown = |association: DeclarationAssociation<'_, '_, '_, TfResource>| {
            let DeclarationAssociation::SourceUnknown {
                declaration,
                artifact_path,
            } = association
            else {
                panic!("missing state provenance linked a declaration");
            };
            assert_eq!(declaration, resource);
            assert_eq!(artifact_path, artifact_key.path);
            unknown_visits += 1;
        };
        match kind {
            SourceKind::Terraform => visit_terraform_associations(
                artifact_file,
                REPOSITORY,
                REVISION,
                None,
                &mut visit_unknown,
            )?,
            SourceKind::OpenTofu => visit_opentofu_associations(
                artifact_file,
                REPOSITORY,
                REVISION,
                None,
                &mut visit_unknown,
            )?,
            SourceKind::CloudFormation | SourceKind::Cdk | SourceKind::Pulumi => {
                return Err("unexpected state source kind".into());
            }
        }
        assert_eq!(unknown_visits, 1);

        let input = if provider.starts_with("registry.opentofu.org/") {
            DeclaredConfigPreviewInput::OpenTofu(state.as_bytes())
        } else {
            DeclaredConfigPreviewInput::Terraform(state.as_bytes())
        };
        let previews = preview_declared_configurations(input)?;
        let [preview] = previews.as_ref() else {
            return Err("expected one public state preview".into());
        };
        assert_eq!(preview.declaration_id(), address);
        assert_eq!(
            preview.configuration().resource_type(),
            address.split('.').next().ok_or("missing resource type")?
        );
        assert_eq!(
            preview.configuration().property("id"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        );
    }
    Ok(())
}

#[test]
fn pulumi_export_preserves_exact_urn_resource_and_provider() -> Result<(), Box<dyn Error>> {
    let export = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:prod::app::aws:s3/bucket:Bucket::site","type":"aws:s3/bucket:Bucket","id":"bucket-123","provider":"urn:pulumi:prod::app::pulumi:providers:aws::default::provider-id","inputs":{"BucketName":"production-artifacts"}}]}}"#;
    let parsed = parse_pulumi_export(export)?;
    assert_eq!(
        parsed.stack().map(|stack| stack.as_str()),
        Some("prod::app")
    );
    let [resource] = parsed.resources() else {
        return Err("expected one Pulumi resource".into());
    };
    assert_eq!(
        resource.urn().key(),
        "urn:pulumi:prod::app::aws:s3/bucket:Bucket::site"
    );
    assert_eq!(resource.resource_type(), "aws:s3/bucket:Bucket");
    assert_eq!(resource.id(), Some("bucket-123"));

    let artifact_key = SourceKey {
        repository: REPOSITORY,
        revision: REVISION,
        path: "captures/pulumi-export.json",
    };
    let exact = source(
        artifact_key.repository,
        artifact_key.revision,
        artifact_key.path,
        SourceKind::Pulumi,
    )?;
    let artifact_file = ArtifactFile {
        path: artifact_key.path,
        bytes: export,
    };
    let mut linked_visits = 0;
    visit_pulumi_associations(
        artifact_file,
        REPOSITORY,
        REVISION,
        Some(&exact),
        |association| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("exact Pulumi provenance did not link the parsed declaration");
            };
            assert_eq!(linked.source(), artifact_key);
            assert_eq!(linked.kind(), SourceKind::Pulumi);
            assert_eq!(linked.declaration(), resource);
            assert_eq!(linked.declaration().urn(), resource.urn());
            assert_eq!(
                linked.declaration().resource_type(),
                resource.resource_type()
            );
            assert_eq!(linked.declaration().id(), resource.id());
            assert_eq!(linked.declaration().provider(), resource.provider());
            linked_visits += 1;
        },
    )?;
    assert_eq!(linked_visits, 1);

    let mismatched_sources = [
        source(
            "https://example.com/other",
            REVISION,
            artifact_key.path,
            SourceKind::Pulumi,
        )?,
        source(
            REPOSITORY,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            artifact_key.path,
            SourceKind::Pulumi,
        )?,
        source(
            REPOSITORY,
            REVISION,
            artifact_key.path,
            SourceKind::Terraform,
        )?,
        source(
            REPOSITORY,
            REVISION,
            "captures/another-export.json",
            SourceKind::Pulumi,
        )?,
    ];
    for mismatched in &mismatched_sources {
        let mut rejected_visits = 0;
        visit_pulumi_associations(
            artifact_file,
            REPOSITORY,
            REVISION,
            Some(mismatched),
            |association| {
                let DeclarationAssociation::SourceUnknown {
                    declaration,
                    artifact_path,
                } = association
                else {
                    panic!("unmatched Pulumi provenance linked a declaration");
                };
                assert_eq!(declaration, resource);
                assert_eq!(artifact_path, artifact_key.path);
                rejected_visits += 1;
            },
        )?;
        assert_eq!(rejected_visits, 1);

        let mut recovered_visits = 0;
        visit_pulumi_associations(
            artifact_file,
            REPOSITORY,
            REVISION,
            Some(&exact),
            |association| {
                let DeclarationAssociation::SourceLinked(linked) = association else {
                    panic!("exact Pulumi provenance did not recover after rejection");
                };
                assert_eq!(linked.declaration(), resource);
                assert_eq!(linked.source(), artifact_key);
                assert_eq!(linked.kind(), SourceKind::Pulumi);
                recovered_visits += 1;
            },
        )?;
        assert_eq!(recovered_visits, 1);
    }
    let mut unknown_visits = 0;
    visit_pulumi_associations(artifact_file, REPOSITORY, REVISION, None, |association| {
        let DeclarationAssociation::SourceUnknown {
            declaration,
            artifact_path,
        } = association
        else {
            panic!("missing Pulumi provenance linked a declaration");
        };
        assert_eq!(declaration, resource);
        assert_eq!(artifact_path, artifact_key.path);
        unknown_visits += 1;
    })?;
    assert_eq!(unknown_visits, 1);

    assert_eq!(
        resource.provider().map(|provider| provider.as_str()),
        Some("urn:pulumi:prod::app::pulumi:providers:aws::default::provider-id")
    );
    assert_eq!(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:prod::app::aws:s3/bucket:Bucket::site","type":"aws:s3/bucket:Bucket","id":false}]}}"#)
            .as_ref()
            .err(),
        Some(&PulumiError::InvalidId)
    );
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(export))?;
    let [preview] = previews.as_ref() else {
        return Err("expected one public Pulumi preview".into());
    };
    assert_eq!(preview.declaration_id(), resource.urn().as_str());
    assert_eq!(
        preview.configuration().resource_type(),
        "aws:s3/bucket:Bucket"
    );
    assert_eq!(
        preview.configuration().property("BucketName"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::String(
            "production-artifacts".to_owned()
        )))
    );
    Ok(())
}

#[test]
fn cloudformation_public_preview_preserves_declared_value() -> Result<(), Box<dyn Error>> {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"BucketName":"production-artifacts"}}}}"#;
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(template))?;
    let [preview] = previews.as_ref() else {
        return Err("expected one public CloudFormation preview".into());
    };
    assert_eq!(preview.declaration_id(), "Bucket");
    assert_eq!(preview.configuration().resource_type(), "AWS::S3::Bucket");
    assert!(matches!(
        preview.configuration().property("BucketName")?,
        DeclaredPropertyValue::Known(DeclaredValue::String(value))
            if value == "production-artifacts"
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(1112), ..ProptestConfig::default() })]

    #[test]
    fn public_cloudformation_visit_rejects_adjacent_revision_then_recovers(
        logical_id in "[A-Z][A-Za-z0-9]{0,24}",
        revision_prefix in prop_oneof![
            "[a-f1-9][a-f0-9]{38}",
            "[a-f1-9][a-f0-9]{62}",
        ],
    ) {
        let template = format!(r#"{{"Resources":{{"{logical_id}":{{"Type":"AWS::S3::Bucket"}}}}}}"#);
        let revision = format!("{revision_prefix}a");
        let adjacent_revision = format!("{revision_prefix}b");
        let expected = SourceKey {
            repository: REPOSITORY,
            revision: &revision,
            path: "iac/main.tf",
        };
        let exact = source(REPOSITORY, expected.revision, expected.path, SourceKind::CloudFormation)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let stale = source(REPOSITORY, &adjacent_revision, expected.path, SourceKind::CloudFormation)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let rows = [(logical_id.as_str(), "AWS::S3::Bucket")];

        assert_associations(template.as_bytes(), expected, Some(&exact), &rows, true)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        assert_associations(template.as_bytes(), expected, Some(&stale), &rows, false)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        assert_associations(template.as_bytes(), expected, Some(&exact), &rows, true)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
    }
}
