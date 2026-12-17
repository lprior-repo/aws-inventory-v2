use std::error::Error;

use inventory_assessment::iac::cdk_assembly::{ArtifactFile, declared_stacks};
use inventory_assessment::iac::cloudformation_resources::parse_template;
use inventory_assessment::iac::declared_config::{
    DeclaredPropertyValue, DeclaredValue, RawValue, normalize_declared_configuration,
};
use inventory_assessment::iac::git_source::{
    ProvenanceError, SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::pulumi_export::parse_pulumi_export;
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, SourceLinkedDeclaration, associate_declaration,
};
use inventory_assessment::iac::terraform_state::{TfCapturedState, TfResourceLookup};
use proptest::prelude::*;
use serde_json::json;

fn source<'a>(
    revision: &'a str,
    path: &'a str,
    kind: SourceKind,
) -> Result<SourceProvenance<'a>, ProvenanceError> {
    parse_source_provenance("https://example.com/inventory", revision, path, kind)
}

fn linked<'declaration, 'source, D>(
    result: DeclarationAssociation<'declaration, '_, 'source, D>,
) -> Option<SourceLinkedDeclaration<'declaration, 'source, D>> {
    match result {
        DeclarationAssociation::SourceLinked(linked) => Some(linked),
        DeclarationAssociation::SourceUnknown { .. } => None,
    }
}

#[test]
fn cloudformation_declaration_links_only_to_its_exact_artifact_provenance()
-> Result<(), Box<dyn Error>> {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
    let declaration = parse_template(template)?;
    let source = source(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "templates/storage.json",
        SourceKind::CloudFormation,
    )?;

    let result = associate_declaration(
        declaration.first().ok_or("missing parsed declaration")?,
        "templates/storage.json",
        SourceKind::CloudFormation,
        Some(&source),
    );
    let linked = linked(result).ok_or("exact path and source should link")?;

    assert_eq!(linked.declaration.logical_id.as_str(), "Bucket");
    assert_eq!(linked.declaration.resource_type.as_str(), "AWS::S3::Bucket");
    assert_eq!(linked.source.repository, "https://example.com/inventory");
    assert_eq!(
        linked.source.revision,
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    );
    assert_eq!(linked.source.path, "templates/storage.json");
    assert_eq!(linked.kind, SourceKind::CloudFormation);
    Ok(())
}

#[test]
fn cdk_declaration_consumer_preserves_exact_file_association() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{"Stack-app":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/app.template.json"}}}}"#;
    let template = br#"{"Resources":{"Database":{"Type":"AWS::RDS::DBInstance"}}}"#;
    let files = [ArtifactFile {
        path: "templates/app.template.json",
        bytes: template,
    }];
    let stacks = declared_stacks(manifest, &files)?;
    let stack = stacks.first().ok_or("missing declared stack")?;
    let source = source(
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "templates/app.template.json",
        SourceKind::Cdk,
    )?;

    let result = associate_declaration(
        stack.resources.first().ok_or("missing stack declaration")?,
        stack.artifact.template_path.as_str(),
        SourceKind::Cdk,
        Some(&source),
    );
    let linked = linked(result).ok_or("exact CDK artifact path should link")?;

    assert_eq!(stack.artifact.artifact_id.as_str(), "Stack-app");
    assert_eq!(linked.declaration.logical_id.as_str(), "Database");
    assert_eq!(
        linked.declaration.resource_type.as_str(),
        "AWS::RDS::DBInstance"
    );
    assert_eq!(linked.source.path, "templates/app.template.json");
    assert_eq!(linked.kind, SourceKind::Cdk);
    Ok(())
}

#[test]
fn a_rejection_after_success_is_unknown_and_does_not_change_the_next_result()
-> Result<(), Box<dyn Error>> {
    let declarations = parse_template(br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#)?;
    let declaration = declarations.first().ok_or("missing declaration")?;
    let source = source(
        "cccccccccccccccccccccccccccccccccccccccc",
        "iac/main.tf",
        SourceKind::Terraform,
    )?;

    let accepted = associate_declaration(
        declaration,
        "iac/main.tf",
        SourceKind::Terraform,
        Some(&source),
    );
    assert!(matches!(accepted, DeclarationAssociation::SourceLinked(_)));

    let rejected = associate_declaration(
        declaration,
        "iac/main.tg",
        SourceKind::Terraform,
        Some(&source),
    );
    assert!(matches!(
        rejected,
        DeclarationAssociation::SourceUnknown {
            declaration: found,
            artifact_path: "iac/main.tg"
        } if found.logical_id.as_str() == "Bucket"
    ));

    let absent = associate_declaration(declaration, "iac/main.tf", SourceKind::Terraform, None);
    assert!(matches!(
        absent,
        DeclarationAssociation::SourceUnknown { .. }
    ));

    let repeated = associate_declaration(
        declaration,
        "iac/main.tf",
        SourceKind::Terraform,
        Some(&source),
    );
    let repeated = linked(repeated).ok_or("valid association must not retain rejection")?;
    assert_eq!(repeated.declaration.logical_id.as_str(), "Bucket");
    assert_eq!(repeated.source.revision, source.key().revision);
    Ok(())
}

#[test]
fn same_artifact_path_at_distinct_revisions_is_distinct_provenance() -> Result<(), Box<dyn Error>> {
    let declaration = "aws_instance_from_resource_name_only";
    let first_source = source(
        "dddddddddddddddddddddddddddddddddddddddd",
        "iac/main.tf",
        SourceKind::Terraform,
    )?;
    let second_source = source(
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        "iac/main.tf",
        SourceKind::Terraform,
    )?;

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
    let first = linked(first).ok_or("first exact provenance should link")?;
    let second = linked(second).ok_or("second exact provenance should link")?;

    assert_eq!(first.source.path, second.source.path);
    assert_ne!(first.source.revision, second.source.revision);
    assert_ne!(first.source, second.source);
    assert_eq!(first.declaration, second.declaration);
    Ok(())
}

#[test]
fn all_declaration_source_formats_use_explicit_source_identity() -> Result<(), Box<dyn Error>> {
    let kinds = [
        SourceKind::CloudFormation,
        SourceKind::Cdk,
        SourceKind::Terraform,
        SourceKind::OpenTofu,
        SourceKind::Pulumi,
    ];

    for (index, kind) in kinds.into_iter().enumerate() {
        let revision = if index % 2 == 0 {
            "ffffffffffffffffffffffffffffffffffffffff"
        } else {
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        };
        let path = "iac/declarations.data";
        let source = source(revision, path, kind)?;
        let declaration = "production-resource-identity";
        let result = associate_declaration(&declaration, path, kind, Some(&source));
        let linked = linked(result).ok_or("matching source kind should link")?;

        assert_eq!(linked.declaration, &declaration);
        assert_eq!(linked.kind, kind);
        assert_eq!(linked.source.path, path);
        assert_eq!(linked.source.revision, revision);
    }
    Ok(())
}

#[test]
fn terraform_declaration_uses_git_path_not_the_resource_address() -> Result<(), Box<dyn Error>> {
    let state = br#"{
        "version": 4,
        "serial": 2,
        "lineage": "8b7a6e5d4c3b2a10",
        "resources": [{
            "mode": "managed",
            "type": "aws_instance",
            "name": "web",
            "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
            "instances": [{"attributes": {"id": "i-0123456789abcdef0"}}]
        }]
    }"#;
    let captured = TfCapturedState::parse(state)?;
    let resource = match captured.lookup_resource("aws_instance.web") {
        TfResourceLookup::Managed(resource) => resource,
        TfResourceLookup::DataSource(_) | TfResourceLookup::Absent => {
            return Err("Terraform resource not found as managed".into());
        }
    };
    let source = source(
        "1234567890abcdef1234567890abcdef12345678",
        "iac/main.tf",
        SourceKind::Terraform,
    )?;

    let result = associate_declaration(
        resource,
        "iac/main.tf",
        SourceKind::Terraform,
        Some(&source),
    );
    let linked = linked(result).ok_or("Terraform path provenance should link")?;
    assert_eq!(linked.declaration.address, "aws_instance.web");
    assert_eq!(linked.declaration.id, "i-0123456789abcdef0");
    assert_eq!(linked.source.path, "iac/main.tf");
    assert_eq!(linked.kind, SourceKind::Terraform);
    Ok(())
}

#[test]
fn pulumi_declaration_uses_exact_urn_resource_and_explicit_path() -> Result<(), Box<dyn Error>> {
    let export = br#"{
        "version": 3,
        "deployment": {"resources": [{
            "urn": "urn:pulumi:prod::app::aws:s3/bucket:Bucket::site",
            "type": "aws:s3/bucket:Bucket",
            "id": "bucket-123"
        }]}
    }"#;
    let parsed = parse_pulumi_export(export)?;
    let declaration = parsed
        .declarations()
        .next()
        .ok_or("missing Pulumi declaration")?;
    let source = source(
        "abcdef0123456789abcdef0123456789abcdef01",
        "infra/Pulumi.yaml",
        SourceKind::Pulumi,
    )?;

    let result = associate_declaration(
        declaration,
        "infra/Pulumi.yaml",
        SourceKind::Pulumi,
        Some(&source),
    );
    let linked = linked(result).ok_or("Pulumi artifact path provenance should link")?;
    assert_eq!(
        linked.declaration.urn.as_str(),
        "urn:pulumi:prod::app::aws:s3/bucket:Bucket::site"
    );
    assert_eq!(linked.declaration.resource_type, "aws:s3/bucket:Bucket");
    assert_eq!(linked.source.path, "infra/Pulumi.yaml");
    assert_eq!(linked.kind, SourceKind::Pulumi);
    Ok(())
}

#[test]
fn configured_declaration_preserves_preview_value_with_exact_source() -> Result<(), Box<dyn Error>>
{
    let configuration = normalize_declared_configuration(
        "AWS::S3::Bucket",
        [(
            "BucketName".to_owned(),
            RawValue::String("production-artifacts".to_owned()),
        )]
        .into_iter()
        .collect(),
    )?;
    let property = configuration.property("BucketName")?;
    let source = source(
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.yaml",
        SourceKind::CloudFormation,
    )?;

    let result = associate_declaration(
        &configuration,
        "stacks/storage.yaml",
        SourceKind::CloudFormation,
        Some(&source),
    );
    let linked = linked(result).ok_or("CloudFormation declaration path should link")?;
    assert_eq!(linked.declaration.resource_type, "AWS::S3::Bucket");
    assert!(matches!(
        property,
        DeclaredPropertyValue::Known(DeclaredValue::String(value))
            if value == "production-artifacts"
    ));
    assert_eq!(linked.source.path, "stacks/storage.yaml");
    assert_eq!(linked.kind, SourceKind::CloudFormation);
    Ok(())
}

#[test]
fn repeated_preview_cannot_reuse_a_key_after_an_invalid_revision() -> Result<(), Box<dyn Error>> {
    let rows = parse_template(br#"{"Resources":{"Data":{"Type":"AWS::S3::Bucket"}}}"#)?;
    let record = rows.first().ok_or("missing bucket")?;
    let valid = source(
        "0123456789abcdef0123456789abcdef01234567",
        "infra.yml",
        SourceKind::CloudFormation,
    )?;
    for _ in 0..2 {
        let linked = linked(associate_declaration(
            record,
            "infra.yml",
            SourceKind::CloudFormation,
            Some(&valid),
        ))
        .ok_or("missing link")?;
        assert_eq!(linked.source, valid.key());
        assert_eq!(linked.declaration.logical_id.as_str(), "Data");
    }
    for invalid in ["", "0000000000000000000000000000000000000000", "main"] {
        let rejected = source(invalid, "infra.yml", SourceKind::CloudFormation);
        assert!(rejected.is_err());
        assert!(
            matches!(associate_declaration(record, "infra.yml", SourceKind::CloudFormation, rejected.as_ref().ok()), DeclarationAssociation::SourceUnknown {
            declaration, artifact_path: "infra.yml"
        } if declaration.logical_id.as_str() == "Data")
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(1112), ..ProptestConfig::default() })]
    #[test]
    fn accepted_and_adverse_repeated_associations_remain_deterministic(
        logical_id in "[A-Z][A-Za-z0-9]{0,24}",
        revision in prop_oneof![
            "[a-f1-9][a-f0-9]{39}",
            "[a-f1-9][a-f0-9]{63}",
        ],
    ) {
        let mut resources = serde_json::Map::new();
        resources.insert(logical_id.clone(), json!({"Type": "AWS::S3::Bucket"}));
        let template = json!({"Resources": resources}).to_string();
        let declarations = parse_template(template.as_bytes())
            .map_err(|err| TestCaseError::fail(err.to_string()))?;
        let declaration = declarations.first()
            .ok_or_else(|| TestCaseError::fail("missing declaration"))?;
        prop_assert_eq!(declaration.logical_id.as_str(), logical_id.as_str());
        prop_assert_ne!(declaration.logical_id.as_str(), "iac/main.tf");

        let source = source(
            &revision,
            "iac/main.tf",
            SourceKind::Terraform,
        ).map_err(|err| TestCaseError::fail(err.to_string()))?;
        let accepted = associate_declaration(
            declaration,
            "iac/main.tf",
            SourceKind::Terraform,
            Some(&source),
        );
        let repeated = associate_declaration(
            declaration,
            "iac/main.tf",
            SourceKind::Terraform,
            Some(&source),
        );
        prop_assert_eq!(&accepted, &repeated);
        prop_assert!(matches!(
            &accepted,
            DeclarationAssociation::SourceLinked(linked)
                if linked.declaration.logical_id.as_str() == logical_id
                    && linked.source.revision == revision
                    && linked.source.path == "iac/main.tf"
        ));

        let adverse = associate_declaration(
            declaration,
            "iac/main.tg",
            SourceKind::Terraform,
            Some(&source),
        );
        prop_assert!(matches!(
            adverse,
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path: "iac/main.tg"
            } if found.logical_id.as_str() == logical_id
        ), "unmatched declaration was attributed");

        let after_adverse = associate_declaration(
            declaration,
            "iac/main.tf",
            SourceKind::Terraform,
            Some(&source),
        );
        prop_assert_eq!(after_adverse, accepted);
    }
}
