use super::*;
use inventory_assessment::iac::config_comparison::{
    ConfigComparisonError, ConfigComparisonInput, DeclarationSourceAssociation,
    DeclarationSourceUnknownReason, SourceBoundConfigComparisonInput,
    compare_declared_configurations_with_source,
};
use inventory_assessment::iac::declared_config::preview_declared_configurations;
use inventory_assessment::iac::git_source::{SourceKind, parse_source_provenance};

fn pulumi_arn_source(fixture: &Fixture, equal: bool) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(serde_json::to_vec(&json!({
        "version":3,
        "deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:ec2/instance:Instance::instance",
            "type":"aws:ec2/instance:Instance","custom":true,"id":ARN_RESOURCE_ID,
            "inputs":serde_json::Value::Object(nested(&fixture.property, scalar_fixture_value(fixture.scalar, equal)?))}]}
    }))?)
}

#[tokio::test]
async fn source_bound_report_preserves_exact_provenance() -> Result<(), Box<dyn Error>> {
    let fixture = ec2_arn_fixture(true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let observations = [&fixture.observation];
    let repository = "https://example.com/inventory";
    let revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let path = "iac/export.json";
    let provenance = parse_source_provenance(repository, revision, path, SourceKind::Pulumi)?;
    let source = pulumi_arn_source(&fixture, true)?;
    let input = DeclaredConfigPreviewInput::Pulumi(source.as_slice());
    let artifact = ArtifactFile {
        path,
        bytes: source.as_slice(),
    };
    let report = compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
        input,
        artifact,
        repository,
        revision,
        provenance: &[provenance],
        comparison: ConfigComparisonInput {
            declaration_endpoints: &[fixture.endpoint],
            properties: &[fixture.property.as_str()],
            observations: &observations,
            index: &index,
            catalog: &fixture.catalog,
        },
    })?;
    let comparison = report
        .comparisons()
        .first()
        .ok_or("source-bound result absent")?;
    assert_eq!(comparison.result(), &PropertyResult::Match);
    assert!(core::ptr::eq(
        comparison
            .observation()
            .ok_or("source observation absent")?,
        &fixture.observation
    ));
    let key = comparison.source_key().ok_or("source key absent")?;
    assert_eq!(
        (key.repository, key.revision, key.path),
        (repository, revision, path)
    );
    assert!(
        matches!(comparison.source_association(), DeclarationSourceAssociation::SourceLinked { source } if source.kind() == SourceKind::Pulumi)
    );
    Ok(())
}

#[tokio::test]
async fn provenance_unknown_and_ambiguous_duplicates_never_invent_keys()
-> Result<(), Box<dyn Error>> {
    let fixture = ec2_arn_fixture(true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let observations = [&fixture.observation];
    let repository = "https://example.com/inventory";
    let revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let path = "iac/export.json";
    let provenance = parse_source_provenance(repository, revision, path, SourceKind::Pulumi)?;
    let source = pulumi_arn_source(&fixture, true)?;
    let input = DeclaredConfigPreviewInput::Pulumi(source.as_slice());
    let artifact = ArtifactFile {
        path,
        bytes: source.as_slice(),
    };
    let wrong_revision = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let wrong = parse_source_provenance(repository, wrong_revision, path, SourceKind::Pulumi)?;
    let unbound = compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
        input,
        artifact,
        repository,
        revision,
        provenance: &[wrong],
        comparison: ConfigComparisonInput {
            declaration_endpoints: &[fixture.endpoint],
            properties: &[fixture.property.as_str()],
            observations: &observations,
            index: &index,
            catalog: &fixture.catalog,
        },
    })?;
    let comparison = unbound
        .comparisons()
        .first()
        .ok_or("unbound comparison absent")?;
    assert_eq!(comparison.result(), &PropertyResult::Match);
    assert!(comparison.source_key().is_none());
    assert!(matches!(
        comparison.source_association(),
        DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::ProvenanceUnbound,
        }
    ));
    let duplicated = [provenance, provenance];
    let ambiguous =
        compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
            input,
            artifact,
            repository,
            revision,
            provenance: &duplicated,
            comparison: ConfigComparisonInput {
                declaration_endpoints: &[fixture.endpoint],
                properties: &[fixture.property.as_str()],
                observations: &observations,
                index: &index,
                catalog: &fixture.catalog,
            },
        })?;
    let comparison = ambiguous
        .comparisons()
        .first()
        .ok_or("duplicate provenance comparison absent")?;
    assert_eq!(comparison.result(), &PropertyResult::Match);
    assert!(comparison.source_key().is_none());
    assert!(matches!(
        comparison.source_association(),
        DeclarationSourceAssociation::SourceUnknown {
            reason: DeclarationSourceUnknownReason::AmbiguousProvenance,
        }
    ));
    Ok(())
}

#[tokio::test]
async fn source_mismatch_preserves_identity_and_mismatched_artifact_is_rejected()
-> Result<(), Box<dyn Error>> {
    let fixture = ec2_arn_fixture(true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let observations = [&fixture.observation];
    let repository = "https://example.com/inventory";
    let revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let path = "iac/export.json";
    let provenance = parse_source_provenance(repository, revision, path, SourceKind::Pulumi)?;
    let matching_source = pulumi_arn_source(&fixture, true)?;
    let input = DeclaredConfigPreviewInput::Pulumi(matching_source.as_slice());
    let mismatch_source = pulumi_arn_source(&fixture, false)?;
    let mismatch_input = DeclaredConfigPreviewInput::Pulumi(mismatch_source.as_slice());
    let mismatch_artifact = ArtifactFile {
        path,
        bytes: mismatch_source.as_slice(),
    };
    let comparison_input = ConfigComparisonInput {
        declaration_endpoints: &[fixture.endpoint],
        properties: &[fixture.property.as_str()],
        observations: &observations,
        index: &index,
        catalog: &fixture.catalog,
    };
    let mismatch = compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
        input: mismatch_input,
        artifact: mismatch_artifact,
        repository,
        revision,
        provenance: &[provenance],
        comparison: comparison_input,
    })?;
    let comparison = mismatch
        .comparisons()
        .first()
        .ok_or("source mismatch absent")?;
    assert_eq!(comparison.result(), &PropertyResult::Mismatch);
    assert!(core::ptr::eq(
        comparison
            .observation()
            .ok_or("mismatch observation absent")?,
        &fixture.observation
    ));
    let wrong_artifact = ArtifactFile {
        path,
        bytes: mismatch_source.as_slice(),
    };
    let rejected = compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
        input,
        artifact: wrong_artifact,
        repository,
        revision,
        provenance: &[provenance],
        comparison: comparison_input,
    });
    assert!(matches!(
        rejected,
        Err(ConfigComparisonError::SourceBindingInputMismatch)
    ));
    Ok(())
}

#[tokio::test]
async fn source_associations_cover_each_supported_iac_format() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let arn_fixture = ec2_arn_fixture(true)?;
    verified_index!(arn_file, arn_directory, arn_entries, arn_evidence, arn_native, arn_outcome; arn_fixture.endpoint, &arn_fixture.reference_observation);
    let arn_outcomes = [arn_outcome];
    let arn_scope = ScopeEvidence::new(arn_fixture.endpoint, 1, &complete, &arn_outcomes[0])?
        .with_native_authority(&arn_native, 0)?;
    let arn_index =
        EdgeIndex::build_with_scope_evidence(&arn_outcomes, std::slice::from_ref(&arn_scope))?;
    let repository = "https://example.com/inventory";
    let revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let value = scalar_fixture_value(fixture.scalar, true)?;

    let cfn = scalar_preview(Some(RESOURCE_ID), &fixture.property, value.clone())?;
    let cdk_template = scalar_preview(Some(RESOURCE_ID), &fixture.property, value.clone())?;
    let cdk_files = [ArtifactFile {
        path: "template.json",
        bytes: cdk_template.as_bytes(),
    }];
    let cdk_manifest = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","environment":"aws://123456789012/us-east-1","properties":{"templateFile":"template.json"}}}}"#;
    let terraform = serde_json::to_vec(&json!({
        "version":4,"serial":7,"lineage":"L",
        "resources":[{"mode":"managed","type":"aws_instance","name":"instance","provider":"hashicorp/aws",
            "instances":[{"index_key":0,"schema_version":0,"id":ARN_RESOURCE_ID,"attributes":{(fixture.property.as_str()):value.clone()}}]}]
    }))?;
    let pulumi = pulumi_arn_source(&arn_fixture, true)?;
    let cdk_artifact = *cdk_files.first().ok_or("CDK artifact absent")?;
    let unbound = PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound);
    let state_only = PropertyResult::Unknown(ComparisonUnknownReason::Declaration(
        inventory_assessment::iac::declared_config::UnknownReason::UnsupportedExpression,
    ));
    let cases = [
        (
            DeclaredConfigPreviewInput::CloudFormation(cfn.as_bytes()),
            ArtifactFile {
                path: "iac/main.json",
                bytes: cfn.as_bytes(),
            },
            SourceKind::CloudFormation,
            "iac/main.json",
            false,
            unbound,
        ),
        (
            DeclaredConfigPreviewInput::Cdk {
                manifest: cdk_manifest,
                files: &cdk_files,
            },
            cdk_artifact,
            SourceKind::Cdk,
            "template.json",
            false,
            PropertyResult::Match,
        ),
        (
            DeclaredConfigPreviewInput::Terraform(&terraform),
            ArtifactFile {
                path: "iac/state.tfstate",
                bytes: &terraform,
            },
            SourceKind::Terraform,
            "iac/state.tfstate",
            true,
            state_only.clone(),
        ),
        (
            DeclaredConfigPreviewInput::OpenTofu(&terraform),
            ArtifactFile {
                path: "iac/state.tofu.tfstate",
                bytes: &terraform,
            },
            SourceKind::OpenTofu,
            "iac/state.tofu.tfstate",
            true,
            state_only,
        ),
        (
            DeclaredConfigPreviewInput::Pulumi(&pulumi),
            ArtifactFile {
                path: "iac/export.json",
                bytes: &pulumi,
            },
            SourceKind::Pulumi,
            "iac/export.json",
            true,
            PropertyResult::Match,
        ),
    ];
    let arn_observations = [&arn_fixture.observation];
    let observations = [&fixture.observation];
    for (input, artifact, kind, path, uses_arn, expected) in cases {
        let provenance = parse_source_provenance(repository, revision, path, kind)?;
        let (selected, selected_index, selected_observations) = if uses_arn {
            (&arn_fixture, &arn_index, &arn_observations)
        } else {
            (&fixture, &index, &observations)
        };
        let report =
            compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
                input,
                artifact,
                repository,
                revision,
                provenance: &[provenance],
                comparison: ConfigComparisonInput {
                    declaration_endpoints: &[selected.endpoint],
                    properties: &[selected.property.as_str()],
                    observations: selected_observations,
                    index: selected_index,
                    catalog: &selected.catalog,
                },
            })?;
        let comparison = report
            .comparisons()
            .first()
            .ok_or("source comparison absent")?;
        assert_eq!(report.comparisons().len(), 1);
        assert_eq!(comparison.result(), &expected);
        let key = comparison
            .source_key()
            .ok_or("source association not linked")?;
        assert_eq!(
            (key.repository, key.revision, key.path),
            (repository, revision, path)
        );
        assert_eq!(
            comparison.observation().is_some(),
            expected == PropertyResult::Match
        );
        assert!(
            matches!(comparison.source_association(), DeclarationSourceAssociation::SourceLinked { source } if source.kind() == kind)
        );
    }
    Ok(())
}

#[test]
fn cdk_source_binding_uses_stack_path_for_repeated_logical_ids() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    let template_a = scalar_preview(
        Some(RESOURCE_ID),
        &fixture.property,
        scalar_fixture_value(fixture.scalar, true)?,
    )?;
    let template_b = scalar_preview(
        Some("bucket-2"),
        &fixture.property,
        scalar_fixture_value(fixture.scalar, true)?,
    )?;
    let files = [
        ArtifactFile {
            path: "templates/a.json",
            bytes: template_a.as_bytes(),
        },
        ArtifactFile {
            path: "templates/b.json",
            bytes: template_b.as_bytes(),
        },
    ];
    let manifest = br#"{"artifacts":{"StackA":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/a.json"}},"StackB":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/b.json"}}}}"#;
    let input = DeclaredConfigPreviewInput::Cdk {
        manifest,
        files: &files,
    };
    let previews = preview_declared_configurations(input)?;
    assert_eq!(previews.len(), 2);
    assert_eq!(previews[0].declaration_id(), "StackA/Bucket");
    assert_eq!(previews[1].declaration_id(), "StackB/Bucket");
    let second_endpoint = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Instance", "bucket-2")?;
    let endpoints = [fixture.endpoint, second_endpoint];
    let repository = "https://example.com/inventory";
    let revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let sources = [
        parse_source_provenance(repository, revision, files[0].path, SourceKind::Cdk)?,
        parse_source_provenance(repository, revision, files[1].path, SourceKind::Cdk)?,
    ];
    let report = compare_declared_configurations_with_source(SourceBoundConfigComparisonInput {
        input,
        artifact: files[0],
        repository,
        revision,
        provenance: &sources,
        comparison: ConfigComparisonInput {
            declaration_endpoints: &endpoints,
            properties: &[fixture.property.as_str()],
            observations: &[],
            index: &EdgeIndex::build(&[])?,
            catalog: &fixture.catalog,
        },
    })?;
    let [first, second] = report.comparisons() else {
        return Err("expected both CDK stack comparisons".into());
    };
    assert_eq!(first.source_key().map(|key| key.path), Some(files[0].path));
    assert_eq!(second.source_key().map(|key| key.path), Some(files[1].path));
    assert_eq!(
        first.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound)
    );
    assert_eq!(
        second.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound)
    );
    Ok(())
}
