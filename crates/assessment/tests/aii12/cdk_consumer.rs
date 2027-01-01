use std::{error::Error, fmt::Write as _};

use super::{REPOSITORY, source};
use inventory_assessment::iac::cdk_assembly::{ArtifactFile, declared_stacks};
use inventory_assessment::iac::cdk_declarations::{
    AssemblyCoverage::{self, Complete, Partial},
    AssemblyDeclarations, DeclarationError, extract_declarations,
};
use inventory_assessment::iac::cloudformation_resources::{PhysicalId, TemplateError};
use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreview, DeclaredConfigPreviewInput, DeclaredPropertyValue, DeclaredValue,
    preview_declared_configurations,
};
use inventory_assessment::iac::git_source::{SourceKey, SourceKind, SourceProvenance};
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, visit_cdk_associations, visit_cloudformation_associations,
};
static MALFORMED: DeclarationError = DeclarationError::Template(TemplateError::MalformedJson);
static TEMPLATE_LIMIT: DeclarationError = DeclarationError::Template(TemplateError::LimitExceeded);

type DeclarationRow<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);
type StackState<'a> = (&'a str, Result<usize, &'a DeclarationError>);

fn assert_report(
    report: &AssemblyDeclarations<'_>,
    coverage: AssemblyCoverage,
    stacks: &[StackState<'_>],
    declarations: &[DeclarationRow<'_>],
) {
    assert_eq!(report.coverage(), coverage);
    let actual_stacks = report.stacks();
    assert_eq!(actual_stacks.len(), stacks.len());
    for (actual, &(id, resources)) in actual_stacks.iter().zip(stacks) {
        assert_eq!(actual.artifact_id(), id);
        assert_eq!(actual.resources().map(|rows| rows.len()), resources);
    }

    let mut actual_declarations = report.declarations();
    for &(artifact_id, logical_id, resource_type, physical_id) in declarations {
        let declaration = actual_declarations.next().expect("missing declaration");
        assert_eq!(declaration.artifact_id, artifact_id);
        assert_eq!(declaration.resource.logical_id.as_str(), logical_id);
        assert_eq!(declaration.resource.resource_type.as_str(), resource_type);
        assert_eq!(
            declaration
                .resource
                .physical_id
                .as_ref()
                .map(PhysicalId::as_str),
            physical_id
        );
    }
    assert!(actual_declarations.next().is_none());
}

fn assert_bucket_preview(preview: &DeclaredConfigPreview, id: &str, bucket_name: &str) {
    assert_eq!(preview.declaration_id(), id);
    assert_eq!(preview.configuration().resource_type(), "AWS::S3::Bucket");
    assert!(matches!(
        preview.configuration().property("BucketName"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
            if value == bucket_name
    ));
}

#[test]
fn cdk_public_preview_uses_the_manifest_artifact_and_recovers_after_substitution()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/storage.json"}}}}"#;
    let path = "templates/storage.json";
    let original = br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"old-data","Properties":{"BucketName":"production-data"}}}}"#;
    let updated = br#"{"Resources":{"Events":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"new-data","Properties":{"BucketName":"production-events"}}}}"#;
    let files = [
        ArtifactFile {
            path: "app.json",
            bytes: br#"{"Resources":{"Guessed":{"Type":"AWS::S3::Bucket","Properties":{"BucketName":"wrong-app"}}}}"#,
        },
        ArtifactFile {
            path: "storage.json",
            bytes: br#"{"Resources":{"Decoy":{"Type":"AWS::S3::Bucket","Properties":{"BucketName":"wrong-basename"}}}}"#,
        },
        ArtifactFile {
            path,
            bytes: original,
        },
    ];
    let stacks = declared_stacks(manifest, &files)?;
    let [stack] = stacks.as_ref() else {
        return Err("expected one declared CDK stack".into());
    };
    assert_eq!(stack.artifact.artifact_id.as_str(), "App");
    assert_eq!(stack.artifact.template_path.as_str(), path);
    assert_eq!(stack.resources.len(), 1);
    assert_eq!(stack.resources[0].logical_id.as_str(), "Data");
    assert_eq!(
        stack.resources[0]
            .physical_id
            .as_ref()
            .map(PhysicalId::as_str),
        Some("old-data")
    );

    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest,
        files: &files,
    })?;
    let [preview] = previews.as_ref() else {
        return Err("expected one public CDK preview".into());
    };
    assert_bucket_preview(preview, "App/Data", "production-data");

    let substituted_path = "templates/other.json";
    let substituted_manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/other.json"}}}}"#;
    let substituted_files = [
        ArtifactFile {
            path,
            bytes: original,
        },
        ArtifactFile {
            path: substituted_path,
            bytes: updated,
        },
    ];
    let substituted_stacks = declared_stacks(substituted_manifest, &substituted_files)?;
    let [substituted_stack] = substituted_stacks.as_ref() else {
        return Err("expected one substituted CDK stack".into());
    };
    assert_eq!(
        substituted_stack.artifact.template_path.as_str(),
        substituted_path
    );
    let substituted_previews = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: substituted_manifest,
        files: &substituted_files,
    })?;
    let [substituted_preview] = substituted_previews.as_ref() else {
        return Err("expected one substituted public CDK preview".into());
    };
    assert_bucket_preview(substituted_preview, "App/Events", "production-events");

    let repeated_previews = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: substituted_manifest,
        files: &substituted_files,
    })?;
    assert_eq!(repeated_previews, substituted_previews);
    Ok(())
}

#[test]
fn cdk_tagged_declaration_rejects_unrelated_source_substitution_and_recovers()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/other.json"}}}}"#;
    let other_path = "templates/other.json";
    let storage_path = "templates/storage.json";
    let files = [
        ArtifactFile {
            path: other_path,
            bytes: br#"{"Resources":{"Events":{"Type":"AWS::SQS::Queue"}}}"#,
        },
        ArtifactFile {
            path: storage_path,
            bytes: br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket"}}}"#,
        },
    ];
    let report = extract_declarations(manifest, &files)?;
    let declaration = report
        .declarations()
        .next()
        .ok_or("missing artifact-bound declaration")?;
    assert_eq!(declaration.artifact_id, "App");
    assert_eq!(declaration.template_path, other_path);
    assert_eq!(declaration.resource.logical_id.as_str(), "Events");

    let revision = "0123456789abcdef0123456789abcdef01234567";
    let artifact_key = SourceKey {
        repository: REPOSITORY,
        revision,
        path: other_path,
    };
    let expected = [("Events", "AWS::SQS::Queue")];
    let unrelated = source(
        REPOSITORY,
        revision,
        storage_path,
        SourceKind::CloudFormation,
    )?;
    let exact = source(REPOSITORY, revision, other_path, SourceKind::CloudFormation)?;
    assert_template_association(
        files[0].bytes,
        artifact_key,
        Some(&unrelated),
        &expected,
        false,
    )?;
    assert_template_association(files[0].bytes, artifact_key, Some(&exact), &expected, true)?;

    Ok(())
}

#[test]
fn parsed_cdk_declaration_links_only_matching_cdk_provenance() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/storage.json"}}}}"#;
    let path = "templates/storage.json";
    let files = [ArtifactFile {
        path,
        bytes: br#"{"Resources":{"Events":{"Type":"AWS::SQS::Queue"}}}"#,
    }];
    let report = extract_declarations(manifest, &files)?;
    let mut declarations = report.declarations();
    let declaration = declarations
        .next()
        .ok_or("missing parsed CDK declaration")?;
    assert!(declarations.next().is_none());
    assert_eq!(declaration.artifact_id, "App");
    assert_eq!(declaration.template_path, path);
    assert_eq!(declaration.resource.logical_id.as_str(), "Events");
    assert_eq!(
        declaration.resource.resource_type.as_str(),
        "AWS::SQS::Queue"
    );

    let revision = "0123456789abcdef0123456789abcdef01234567";
    let exact_cdk_source = source(REPOSITORY, revision, path, SourceKind::Cdk)?;
    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[exact_cdk_source],
        |association| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("exact CDK provenance did not link the parsed declaration");
            };
            assert_eq!(linked.declaration(), declaration.resource);
            assert_eq!(linked.declaration().logical_id.as_str(), "Events");
            assert_eq!(
                linked.declaration().resource_type.as_str(),
                "AWS::SQS::Queue"
            );
            assert_eq!(linked.source().path, declaration.template_path);
            assert_eq!(linked.source().repository, REPOSITORY);
            assert_eq!(linked.source().revision, revision);
            assert_eq!(linked.kind(), SourceKind::Cdk);
        },
    )?;

    let unrelated_cdk_source = source(
        REPOSITORY,
        revision,
        "templates/other.json",
        SourceKind::Cdk,
    )?;
    let mut rejected_visits = 0;
    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[unrelated_cdk_source],
        |association| {
            let DeclarationAssociation::SourceUnknown {
                declaration: unknown,
                artifact_path,
            } = association
            else {
                panic!("unrelated CDK provenance linked the parsed declaration");
            };
            assert_eq!(unknown, declaration.resource);
            assert_eq!(unknown.logical_id.as_str(), "Events");
            assert_eq!(artifact_path, declaration.template_path);
            rejected_visits += 1;
        },
    )?;
    assert_eq!(rejected_visits, 1);

    let mismatched_sources = [
        source(
            "https://example.com/other-inventory",
            revision,
            path,
            SourceKind::Cdk,
        )?,
        source(
            REPOSITORY,
            "fedcba9876543210fedcba9876543210fedcba98",
            path,
            SourceKind::Cdk,
        )?,
        source(REPOSITORY, revision, path, SourceKind::Terraform)?,
    ];
    for mismatched_source in mismatched_sources {
        let mut mismatch_visits = 0;
        visit_cdk_associations(
            manifest,
            &files,
            REPOSITORY,
            revision,
            &[mismatched_source],
            |association| {
                let DeclarationAssociation::SourceUnknown {
                    declaration: unknown,
                    artifact_path,
                } = association
                else {
                    panic!("CDK provenance with mismatched identity linked the declaration");
                };
                assert_eq!(unknown, declaration.resource);
                assert_eq!(unknown.logical_id.as_str(), "Events");
                assert_eq!(artifact_path, declaration.template_path);
                mismatch_visits += 1;
            },
        )?;
        assert_eq!(mismatch_visits, 1);

        let mut recovered_mismatch_visits = 0;
        visit_cdk_associations(
            manifest,
            &files,
            REPOSITORY,
            revision,
            &[exact_cdk_source],
            |association| {
                let DeclarationAssociation::SourceLinked(linked) = association else {
                    panic!("exact CDK provenance did not recover after identity mismatch");
                };
                assert_eq!(linked.declaration(), declaration.resource);
                assert_eq!(linked.source().path, declaration.template_path);
                assert_eq!(linked.source().repository, REPOSITORY);
                assert_eq!(linked.source().revision, revision);
                assert_eq!(linked.kind(), SourceKind::Cdk);
                recovered_mismatch_visits += 1;
            },
        )?;
        assert_eq!(recovered_mismatch_visits, 1);
    }

    let mut recovered_visits = 0;
    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[exact_cdk_source],
        |association| {
            let DeclarationAssociation::SourceLinked(linked) = association else {
                panic!("exact CDK provenance did not recover after rejection");
            };
            assert_eq!(linked.declaration(), declaration.resource);
            assert_eq!(linked.source().path, declaration.template_path);
            assert_eq!(linked.kind(), SourceKind::Cdk);
            recovered_visits += 1;
        },
    )?;
    assert_eq!(recovered_visits, 1);

    Ok(())
}

#[test]
fn cdk_associations_bind_each_stack_template_to_its_exact_provenance() -> Result<(), Box<dyn Error>>
{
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
    let app_source = source(REPOSITORY, revision, app_path, SourceKind::Cdk)?;
    let db_source = source(REPOSITORY, revision, db_path, SourceKind::Cdk)?;
    let mut app_seen = false;
    let mut db_seen = false;

    visit_cdk_associations(
        manifest,
        &files,
        REPOSITORY,
        revision,
        &[db_source, app_source],
        |association| match association {
            DeclarationAssociation::SourceLinked(linked) => {
                let (seen, path, resource_type) = match linked.declaration().logical_id.as_str() {
                    "Bucket" => (&mut app_seen, app_path, "AWS::S3::Bucket"),
                    "Queue" => (&mut db_seen, db_path, "AWS::SQS::Queue"),
                    other => panic!("unexpected CDK declaration {other}"),
                };
                assert!(!*seen);
                *seen = true;
                assert_eq!(linked.source().path, path);
                assert_eq!(linked.source().repository, REPOSITORY);
                assert_eq!(linked.source().revision, revision);
                assert_eq!(linked.kind(), SourceKind::Cdk);
                assert_eq!(linked.declaration().resource_type.as_str(), resource_type);
            }
            DeclarationAssociation::SourceUnknown { .. } => {
                panic!("matching per-template CDK provenance was not linked");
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
        &[unrelated_db, app_source],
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
        &[app_source, db_source],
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
                panic!("exact CDK provenance did not recover after a rejected artifact");
            }
        },
    )?;
    assert!(app_seen && db_seen);
    Ok(())
}

#[test]
fn cdk_macro_root_with_empty_resources_is_partial_and_recovers() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.json"}}}}"#;
    let path = "templates/app.json";
    let original = br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket","Properties":{"policy":{"Fn::Transform":{"Name":"AWS::Include","Parameters":{"Location":"source.yaml"}}}}}}}"#;
    let transformed = br#"{"Transform":"MyMacro","Resources":{}}"#;
    let recovered = br#"{"Resources":{"Events":{"Type":"AWS::SQS::Queue"}}}"#;
    let original_files = [ArtifactFile {
        path,
        bytes: original,
    }];
    let report = extract_declarations(manifest, &original_files)?;
    assert_report(
        &report,
        Complete,
        &[("App", Ok(1))],
        &[("App", "Data", "AWS::S3::Bucket", None)],
    );

    let transformed_files = [ArtifactFile {
        path,
        bytes: transformed,
    }];
    let resolved_report = extract_declarations(manifest, &transformed_files)?;
    let unsupported = DeclarationError::Template(TemplateError::UnsupportedRootIntrinsic);
    assert_report(
        &resolved_report,
        Partial,
        &[("App", Err(&unsupported))],
        &[],
    );

    let recovered_files = [ArtifactFile {
        path,
        bytes: recovered,
    }];
    let declaration_report = extract_declarations(manifest, &recovered_files)?;
    assert_report(
        &declaration_report,
        Complete,
        &[("App", Ok(1))],
        &[("App", "Events", "AWS::SQS::Queue", None)],
    );
    Ok(())
}

#[test]
fn cdk_source_report_retains_healthy_siblings_then_clears_on_stackless_input()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"app.json"}},"Db":{"type":"aws:cloudformation:stack","properties":{"templateFile":"db.json"}}}}"#;
    let stackless = br#"{"artifacts":{"Assets":{"type":"cdk:asset-manifest"}}}"#;
    let bucket = br#"{"Resources":{"Old":{"Type":"AWS::S3::Bucket"}}}"#;
    let table = br#"{"Resources":{"New":{"Type":"AWS::DynamoDB::Table"}}}"#;
    let initial_files = [
        ArtifactFile {
            path: "app.json",
            bytes: bucket,
        },
        ArtifactFile {
            path: "db.json",
            bytes: bucket,
        },
    ];
    let report = extract_declarations(manifest, &initial_files)?;
    assert_report(
        &report,
        Complete,
        &[("App", Ok(1)), ("Db", Ok(1))],
        &[
            ("App", "Old", "AWS::S3::Bucket", None),
            ("Db", "Old", "AWS::S3::Bucket", None),
        ],
    );

    let partial_files = [
        ArtifactFile {
            path: "app.json",
            bytes: b"{",
        },
        ArtifactFile {
            path: "db.json",
            bytes: table,
        },
    ];
    let resolved_report = extract_declarations(manifest, &partial_files)?;
    assert_report(
        &resolved_report,
        Partial,
        &[("App", Err(&MALFORMED)), ("Db", Ok(1))],
        &[("Db", "New", "AWS::DynamoDB::Table", None)],
    );

    let recovered_report = extract_declarations(stackless, &partial_files)?;
    assert_report(&recovered_report, Complete, &[], &[]);
    let recovered = extract_declarations(manifest, &initial_files)?;
    assert_report(
        &recovered,
        Complete,
        &[("App", Ok(1)), ("Db", Ok(1))],
        &[
            ("App", "Old", "AWS::S3::Bucket", None),
            ("Db", "Old", "AWS::S3::Bucket", None),
        ],
    );
    Ok(())
}

fn assert_template_association(
    template: &[u8],
    artifact_key: SourceKey<'_>,
    provenance: Option<&SourceProvenance<'_>>,
    expected: &[(&str, &str)],
    expected_linked: bool,
) -> Result<(), Box<dyn Error>> {
    let mut matched = vec![false; expected.len()];
    let mut callback_count = 0;
    visit_cloudformation_associations(
        ArtifactFile {
            path: artifact_key.path,
            bytes: template,
        },
        artifact_key.repository,
        artifact_key.revision,
        provenance,
        |association| {
            let declaration = match association {
                DeclarationAssociation::SourceLinked(linked) if expected_linked => {
                    assert_eq!(linked.source(), artifact_key);
                    assert_eq!(linked.kind(), SourceKind::CloudFormation);
                    linked.declaration()
                }
                DeclarationAssociation::SourceUnknown {
                    declaration,
                    artifact_path,
                } if !expected_linked => {
                    assert_eq!(artifact_path, artifact_key.path);
                    declaration
                }
                _ => panic!("CDK manifest association had the wrong source status"),
            };
            let identity = (
                declaration.logical_id.as_str(),
                declaration.resource_type.as_str(),
            );
            let Some(index) = expected
                .iter()
                .position(|expected_iter| *expected_iter == identity)
            else {
                panic!("CDK manifest association had an unexpected declaration");
            };
            assert!(
                !matched[index],
                "CDK manifest association duplicated a declaration"
            );
            matched[index] = true;
            callback_count += 1;
        },
    )?;

    assert_eq!(callback_count, expected.len());
    assert!(matched.into_iter().all(|was_matched| was_matched));
    Ok(())
}

fn assert_manifest_template_association(
    manifest: &[u8],
    files: &[ArtifactFile<'_>],
    revision: &str,
    provenance_path: &str,
    expected_linked: bool,
) -> Result<(), Box<dyn Error>> {
    let stacks = declared_stacks(manifest, files)?;
    let [stack] = stacks.as_ref() else {
        return Err("expected one declared CDK stack".into());
    };
    let artifact_path = stack.artifact.template_path.as_str();
    let template = files
        .iter()
        .find(|file| file.path == artifact_path)
        .ok_or("manifest template file is missing")?;
    let artifact_key = SourceKey {
        repository: REPOSITORY,
        revision,
        path: artifact_path,
    };
    let provenance = source(
        REPOSITORY,
        revision,
        provenance_path,
        SourceKind::CloudFormation,
    )?;
    let expected = [("Data", "AWS::S3::Bucket"), ("Events", "AWS::SQS::Queue")];
    assert_eq!(stack.resources.len(), expected.len());
    assert_template_association(
        template.bytes,
        artifact_key,
        Some(&provenance),
        &expected,
        expected_linked,
    )
}

#[test]
fn cdk_manifest_template_uses_the_public_cloudformation_association_boundary()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/storage.json"}}}}"#;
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
            path: "templates/storage.json",
            bytes: br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket"},"Events":{"Type":"AWS::SQS::Queue"}}}"#,
        },
    ];
    let revision = "0123456789abcdef0123456789abcdef01234567";

    assert_manifest_template_association(
        manifest,
        &files,
        revision,
        "templates/storage.json",
        true,
    )?;
    assert_manifest_template_association(manifest, &files, revision, "storage.json", false)?;
    Ok(())
}

fn shared_template_manifest(ids: &[&str], path: &str) -> Result<String, std::fmt::Error> {
    let mut manifest = String::from(r#"{"artifacts":{"#);
    for (index, id) in ids.iter().enumerate() {
        if index != 0 {
            manifest.push(',');
        }
        write!(
            manifest,
            r#""{id}":{{"type":"aws:cloudformation:stack","properties":{{"templateFile":"{path}"}}}}"#,
        )?;
    }
    manifest.push_str("}}");
    Ok(manifest)
}

#[test]
fn cdk_source_report_preserves_healthy_stacks_at_aggregate_limit_and_recovers()
-> Result<(), Box<dyn Error>> {
    const TEMPLATE_BYTES: usize = 1_048_576;
    let ids = [
        "S00", "S01", "S02", "S03", "S04", "S05", "S06", "S07", "S08", "S09", "S10", "S11", "S12",
        "S13", "S14", "S15", "S16",
    ];
    let [healthy @ .., limited] = ids;
    let path = "templates/shared.json";
    let single = shared_template_manifest(&[limited], path)?;
    let before = [ArtifactFile {
        path,
        bytes: br#"{"Resources":{"Retired":{"Type":"AWS::SNS::Topic"}}}"#,
    }];
    let report = extract_declarations(single.as_bytes(), &before)?;
    assert_report(
        &report,
        Complete,
        &[(limited, Ok(1))],
        &[(limited, "Retired", "AWS::SNS::Topic", None)],
    );

    let manifest = shared_template_manifest(&ids, path)?;
    let mut template = Vec::with_capacity(TEMPLATE_BYTES);
    template.extend_from_slice(br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket"}}}"#);
    template.resize(TEMPLATE_BYTES, b' ');
    let files = [ArtifactFile {
        path,
        bytes: &template,
    }];
    let resolved_report = extract_declarations(manifest.as_bytes(), &files)?;
    let stacks: Vec<_> = ids
        .iter()
        .map(|&id| {
            let resources = if id == limited {
                Err(&TEMPLATE_LIMIT)
            } else {
                Ok(1)
            };
            (id, resources)
        })
        .collect();
    let declarations: Vec<_> = healthy
        .iter()
        .map(|&id| (id, "Data", "AWS::S3::Bucket", None))
        .collect();
    assert_report(&resolved_report, Partial, &stacks, &declarations);

    let after = [ArtifactFile {
        path,
        bytes: br#"{"Resources":{"Events":{"Type":"AWS::SQS::Queue"}}}"#,
    }];
    let extracted_report = extract_declarations(single.as_bytes(), &after)?;
    assert_report(
        &extracted_report,
        Complete,
        &[(limited, Ok(1))],
        &[(limited, "Events", "AWS::SQS::Queue", None)],
    );
    Ok(())
}
