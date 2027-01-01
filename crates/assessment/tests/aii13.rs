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

use std::collections::BTreeMap;

use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_resources::{TemplateError, parse_template};
use inventory_assessment::iac::declared_config::{
    ConfiguredValue, DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewInput,
    DeclaredConfiguration, DeclaredPropertyValue, DeclaredValue, RawProperty, RawValue,
    UnknownReason, normalize_declared_configuration, normalize_declared_property,
    parse_declared_value, preview_declared_configurations,
};
use inventory_assessment::iac::git_source::{
    SourceKey, SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::pulumi_export::{PulumiError, parse_pulumi_export};
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, visit_cloudformation_associations, visit_pulumi_associations,
};
use proptest::prelude::*;

#[path = "aii13/regressions.rs"]
mod regressions;

#[path = "aii13/preview.rs"]
mod preview;

fn associated_property<'configuration, 'expected, 'identity>(
    configuration: &'configuration DeclaredConfiguration,
    expected: SourceKey<'expected>,
    provenance: &SourceProvenance<'identity>,
    property: &str,
) -> Result<DeclaredPropertyValue<'configuration>, Box<dyn std::error::Error>> {
    let template = serde_json::to_vec(&serde_json::json!({
        "Resources": {
            "Associated": {
                "Type": configuration.resource_type(),
            },
        },
    }))?;
    let source = if provenance.kind() == SourceKind::CloudFormation {
        Some(provenance)
    } else {
        None
    };
    let mut linked = false;
    visit_cloudformation_associations(
        ArtifactFile {
            path: expected.path,
            bytes: &template,
        },
        expected.repository,
        expected.revision,
        source,
        |association| match association {
            DeclarationAssociation::SourceLinked(source_linked_source) => {
                assert_eq!(source_linked_source.source(), expected);
                assert_eq!(source_linked_source.kind(), SourceKind::CloudFormation);
                assert_eq!(
                    source_linked_source.declaration().resource_type.as_str(),
                    configuration.resource_type()
                );
                linked = true;
            }
            DeclarationAssociation::SourceUnknown { artifact_path, .. } => {
                assert_eq!(artifact_path, expected.path);
            }
        },
    )?;
    if !linked {
        return Err("declaration did not retain the exact source association".into());
    }
    Ok(configuration.property(property)?)
}

fn associated_pulumi_property<'configuration, 'expected, 'identity>(
    configuration: &'configuration DeclaredConfiguration,
    expected: SourceKey<'expected>,
    provenance: &SourceProvenance<'identity>,
    property: &str,
) -> Result<DeclaredPropertyValue<'configuration>, Box<dyn std::error::Error>> {
    const EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket"}]}}"#;
    let source = if provenance.kind() == SourceKind::Pulumi {
        Some(provenance)
    } else {
        None
    };
    let mut linked = false;
    visit_pulumi_associations(
        ArtifactFile {
            path: expected.path,
            bytes: EXPORT,
        },
        expected.repository,
        expected.revision,
        source,
        |association| match association {
            DeclarationAssociation::SourceLinked(source_linked_source) => {
                assert_eq!(source_linked_source.source(), expected);
                assert_eq!(source_linked_source.kind(), SourceKind::Pulumi);
                assert_eq!(
                    source_linked_source.declaration().resource_type(),
                    "aws:s3/bucket:Bucket"
                );
                linked = true;
            }
            DeclarationAssociation::SourceUnknown { artifact_path, .. } => {
                assert_eq!(artifact_path, expected.path);
            }
        },
    )?;
    if !linked {
        return Err("Pulumi declaration did not retain the exact source association".into());
    }
    Ok(configuration.property(property)?)
}

#[test]
fn iac_i13_pulumi_checkpoint_unknown_reason_is_independent_of_plaintext_member_order()
-> Result<(), Box<dyn std::error::Error>> {
    const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.checkpoint",
        SourceKind::Pulumi,
    )?;
    let nested_secret = serde_json::json!({
        "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
        "plaintext": "[[[[[0]]]]]",
    })
    .to_string();
    let unknown_orders = [
        format!(r#"{{"a":1e400,"b":{nested_secret}}}"#),
        format!(r#"{{"b":{nested_secret},"a":1e400}}"#),
    ];

    for plaintext in &unknown_orders {
        let preview = pulumi_preview_for_inputs(serde_json::json!({
            "checkpoint": {
                "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
                "plaintext": plaintext,
            },
            "enabled": true,
        }))?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "checkpoint",
            DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded),
        )?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "enabled",
            DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
        )?;
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_shallow_unsupported_number_remains_unsupported()
-> Result<(), Box<dyn std::error::Error>> {
    const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.checkpoint",
        SourceKind::Pulumi,
    )?;
    let plaintext_orders = [r#"{"a":1e400,"b":0}"#, r#"{"b":0,"a":1e400}"#];

    for plaintext in plaintext_orders {
        let preview = pulumi_preview_for_inputs(serde_json::json!({
            "checkpoint": {
                "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
                "plaintext": plaintext,
            },
            "enabled": true,
        }))?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "checkpoint",
            DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression),
        )?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "enabled",
            DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
        )?;
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_checkpoint_depth_cutoff_is_independent_of_document_quota_order()
-> Result<(), Box<dyn std::error::Error>> {
    const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.checkpoint",
        SourceKind::Pulumi,
    )?;
    let plaintext_orders = [
        r#"{"a":[[[[[[0]]]]]],"b":0}"#,
        r#"{"b":0,"a":[[[[[[0]]]]]]}"#,
    ];
    let accepted_filler = vec![true; 4_075];
    let rejected_filler = vec![true; accepted_filler.len() + 1];
    let inputs_for = |filler: &[bool], plaintext| {
        serde_json::json!({
            "filler": filler,
            "checkpoint": {
                "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
                "plaintext": plaintext,
            },
            "enabled": true,
        })
    };
    let mut previews = Vec::with_capacity(plaintext_orders.len());

    for plaintext in plaintext_orders {
        let preview = pulumi_preview_for_inputs(inputs_for(&accepted_filler, plaintext))?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "checkpoint",
            DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded),
        )?;
        assert_associated_pulumi_property(
            preview.configuration(),
            &provenance,
            "enabled",
            DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
        )?;
        previews.push(preview);

        let Err(error) = pulumi_preview_for_inputs(inputs_for(&rejected_filler, plaintext)) else {
            return Err("checkpoint beyond the document quota was published".into());
        };
        assert_eq!(
            error.downcast_ref(),
            Some(&inventory_assessment::iac::declared_config::DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )),
        );
    }
    assert_eq!(previews[0], previews[1]);
    Ok(())
}

#[test]
fn iac_i13_pulumi_malformed_checkpoint_uses_last_document_node_and_replays_through_consumer()
-> Result<(), Box<dyn std::error::Error>> {
    const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.checkpoint",
        SourceKind::Pulumi,
    )?;

    let filler = vec![true; 4_082];
    let accepted_inputs = |plaintext| {
        serde_json::json!({
            "filler": &filler,
            "payload": {
                "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
                "plaintext": plaintext,
            },
            "enabled": true,
        })
    };
    let accepted = pulumi_preview_for_inputs(accepted_inputs("0"))?;
    assert_associated_pulumi_property(
        accepted.configuration(),
        &provenance,
        "payload",
        DeclaredPropertyValue::Known(&DeclaredValue::Sensitive),
    )?;
    assert_associated_pulumi_property(
        accepted.configuration(),
        &provenance,
        "enabled",
        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
    )?;

    let malformed = pulumi_preview_for_inputs(accepted_inputs("0:0"))?;
    assert_associated_pulumi_property(
        malformed.configuration(),
        &provenance,
        "payload",
        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression),
    )?;
    assert_associated_pulumi_property(
        malformed.configuration(),
        &provenance,
        "enabled",
        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
    )?;

    let Err(limit) = pulumi_preview_for_inputs(accepted_inputs("[0]")) else {
        return Err("over-budget checkpoint was published".into());
    };
    assert_eq!(
        limit.downcast_ref(),
        Some(
            &inventory_assessment::iac::declared_config::DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )
        ),
    );

    let replayed = pulumi_preview_for_inputs(accepted_inputs("0"))?;
    assert_eq!(replayed, accepted);
    assert_associated_pulumi_property(
        replayed.configuration(),
        &provenance,
        "payload",
        DeclaredPropertyValue::Known(&DeclaredValue::Sensitive),
    )?;
    assert_associated_pulumi_property(
        replayed.configuration(),
        &provenance,
        "enabled",
        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
    )?;
    Ok(())
}

#[test]
fn iac_i13_pulumi_number_source_token_fits_when_normalized_number_is_longer()
-> Result<(), Box<dyn std::error::Error>> {
    const CONFIGURATION_BYTE_LIMIT: usize = 16 * 1024;
    const NUMBER_TOKEN: &str = "1e1";
    let padding =
        "x".repeat(CONFIGURATION_BYTE_LIMIT - "number".len() - "pad".len() - NUMBER_TOKEN.len());
    let bytes = format!(
        r#"{{"version":3,"deployment":{{"resources":[{{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","inputs":{{"number":{NUMBER_TOKEN},"pad":"{padding}"}}}}]}}}}"#,
    );
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes.as_bytes()))?;
    let [preview] = previews.as_ref() else {
        return Err("expected one Pulumi numeric-boundary preview".into());
    };
    let expected_number = serde_json::Number::from_f64(10.0).ok_or("finite number")?;
    assert_eq!(
        preview.configuration().property("number"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Number(
            expected_number
        ))),
    );
    assert_eq!(
        preview.configuration().property("pad"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::String(
            padding
        ))),
    );
    Ok(())
}

fn assert_associated_pulumi_property<'configuration, 'identity>(
    configuration: &'configuration DeclaredConfiguration,
    provenance: &SourceProvenance<'identity>,
    property: &str,
    expected: DeclaredPropertyValue<'configuration>,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        associated_pulumi_property(configuration, provenance.key(), provenance, property)?,
        expected,
    );
    Ok(())
}

fn pulumi_preview_for_inputs(
    inputs: serde_json::Value,
) -> Result<DeclaredConfigPreview, Box<dyn std::error::Error>> {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "version": 3,
        "deployment": {
            "resources": [{
                "urn": "urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket",
                "type": "aws:s3/bucket:Bucket",
                "inputs": inputs,
            }],
        },
    }))?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))?;
    let [preview]: [DeclaredConfigPreview; 1] = previews
        .into_vec()
        .try_into()
        .map_err(|_| "expected exactly one Pulumi preview")?;
    Ok(preview)
}

#[test]
fn iac_i13_preserves_configuration_results_through_the_source_consumer()
-> Result<(), Box<dyn std::error::Error>> {
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/storage.yaml",
        SourceKind::CloudFormation,
    )?;
    let expected = provenance.key();
    let configured = |value| {
        normalize_declared_configuration(
            "AWS::IAM::Policy",
            BTreeMap::from([(String::from("Resource"), value)]),
        )
    };
    let literal = "arn:aws:s3:::bucket/home/${aws:username}/*";
    let known = configured(RawValue::from_cloudformation_literal(String::from(literal)))?;
    let known_value = DeclaredValue::String(String::from(literal));

    assert_eq!(
        associated_property(&known, expected, &provenance, "Resource")?,
        DeclaredPropertyValue::Known(&known_value)
    );
    let repeated = configured(RawValue::from_cloudformation_literal(String::from(literal)))?;
    assert_eq!(
        associated_property(&repeated, expected, &provenance, "Resource")?,
        DeclaredPropertyValue::Known(&known_value)
    );
    let unresolved = configured(RawValue::from_cloudformation_literal(String::from(
        "{{resolve:ssm:/app/bucket}}",
    )))?;
    assert_eq!(
        associated_property(&unresolved, expected, &provenance, "Resource")?,
        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression)
    );

    let aggregate = configured(RawValue::array(Box::new([
        RawValue::string(String::from(literal)),
        RawValue::unsupported_expression(),
    ])))?;
    assert_eq!(
        associated_property(&aggregate, expected, &provenance, "Resource")?,
        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression)
    );
    let recovered_literal = "arn:aws:s3:::bucket/recovered/${aws:username}/*";
    let recovered = configured(RawValue::from_cloudformation_literal(String::from(
        recovered_literal,
    )))?;
    let recovered_value = DeclaredValue::String(String::from(recovered_literal));
    assert_eq!(
        associated_property(&recovered, expected, &provenance, "Resource")?,
        DeclaredPropertyValue::Known(&recovered_value)
    );

    let states = normalize_declared_configuration(
        "AWS::IAM::Policy",
        BTreeMap::from([(String::from("ExplicitNull"), RawValue::null())]),
    )?;
    assert_eq!(
        associated_property(&states, expected, &provenance, "ExplicitNull")?,
        DeclaredPropertyValue::ExplicitNull
    );
    assert_eq!(
        associated_property(&states, expected, &provenance, "Omitted")?,
        DeclaredPropertyValue::Absent
    );
    Ok(())
}

#[test]
fn iac_i13_source_type_grammars_are_checked_at_the_public_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    let pulumi_custom = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Custom::Foo.Bar::resource","type":"Custom::Foo.Bar"}]}}"#;
    let pulumi_invalid = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1aws:s3/bucket:Bucket::resource","type":"1aws:s3/bucket:Bucket"}]}}"#;

    let first = parse_pulumi_export(pulumi_custom)?;
    let Some(resource) = first.resources().first() else {
        return Err("Pulumi did not retain the valid custom type".into());
    };
    assert_eq!(resource.resource_type(), "Custom::Foo.Bar");
    assert_eq!(
        parse_pulumi_export(pulumi_invalid),
        Err(PulumiError::InvalidUrn)
    );
    let recovered = parse_pulumi_export(pulumi_custom)?;
    let Some(present_resource) = recovered.resources().first() else {
        return Err("Pulumi did not recover after rejecting the invalid type".into());
    };
    assert_eq!(present_resource.resource_type(), "Custom::Foo.Bar");

    assert_eq!(
        parse_template(br#"{"Resources":{"Example":{"Type":"Custom::Foo.Bar"}}}"#),
        Err(TemplateError::InvalidResourceType)
    );
    Ok(())
}

#[test]
fn iac_i13_preserves_known_scalar_after_unsupported_input() -> Result<(), Box<dyn std::error::Error>>
{
    let accepted = normalize_declared_property(
        " AWS::S3::Bucket ",
        " Versioning . Status ",
        RawProperty::Present(RawValue::string(String::from("Enabled"))),
    )?;
    assert_eq!(accepted.resource_type(), "AWS::S3::Bucket");
    assert_eq!(
        accepted.property_path(),
        &[String::from("Versioning"), String::from("Status")]
    );
    assert_eq!(
        accepted.value(),
        &ConfiguredValue::Known(DeclaredValue::String(String::from("Enabled")))
    );

    let mut intrinsic = BTreeMap::new();
    let _previous = intrinsic.insert(
        String::from("Fn::Sub"),
        RawValue::unresolved_expression(UnknownReason::UnsupportedExpression),
    );
    let rejected = parse_declared_value(
        "AWS::S3::Bucket",
        "Versioning.Status",
        RawProperty::Present(RawValue::object(intrinsic)),
    );
    assert_eq!(
        rejected,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    let accepted_again = normalize_declared_property(
        " AWS::S3::Bucket ",
        " Versioning . Status ",
        RawProperty::Present(RawValue::string(String::from("Recovered"))),
    )?;
    assert_eq!(accepted_again.resource_type(), accepted.resource_type());
    assert_eq!(accepted_again.property_path(), accepted.property_path());
    assert_eq!(
        accepted_again.value(),
        &ConfiguredValue::Known(DeclaredValue::String(String::from("Recovered")))
    );
    Ok(())
}

#[test]
fn iac_i13_distinguishes_absent_from_explicit_null() {
    let absent = parse_declared_value("AWS::S3::Bucket", "Versioning.Status", RawProperty::Absent);
    let explicit_null = parse_declared_value(
        "AWS::S3::Bucket",
        "Versioning.Status",
        RawProperty::Present(RawValue::null()),
    );
    assert_eq!(absent, ConfiguredValue::Absent);
    assert_eq!(explicit_null, ConfiguredValue::ExplicitNull);
    assert_ne!(absent, explicit_null);
}

#[test]
fn iac_i13_preserves_nested_values_and_redacts_sensitive_payloads()
-> Result<(), Box<dyn std::error::Error>> {
    let mut nested = BTreeMap::new();
    let _previous = nested.insert(
        String::from("Owner"),
        RawValue::sensitive(Box::new(RawValue::string(String::from("private-owner")))),
    );
    let _converted_previous = nested.insert(String::from("Public"), RawValue::boolean(true));
    let parsed = normalize_declared_property(
        "AWS::S3::Bucket",
        "Tags",
        RawProperty::Present(RawValue::object(nested)),
    )?;
    let ConfiguredValue::Known(DeclaredValue::Object(fields)) = parsed.value() else {
        return Err("nested object was not retained as a known value".into());
    };
    assert_eq!(
        fields.get("Public"),
        Some(&ConfiguredValue::Known(DeclaredValue::Boolean(true)))
    );
    assert!(matches!(
        fields.get("Owner"),
        Some(ConfiguredValue::Known(DeclaredValue::Sensitive))
    ));
    assert!(!format!("{fields:?}").contains("private-owner"));
    Ok(())
}

#[test]
fn iac_i13_accepts_seven_nested_levels_and_rejects_eight() {
    let wrap = |depth| {
        (0..depth).fold(RawValue::boolean(true), |value, _| {
            RawValue::array(vec![value].into_boxed_slice())
        })
    };
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Tags",
            RawProperty::Present(wrap(50_000)),
        ),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
    assert!(matches!(
        parse_declared_value("AWS::S3::Bucket", "Tags", RawProperty::Present(wrap(7)),),
        ConfiguredValue::Known(_)
    ));
    assert_eq!(
        parse_declared_value("AWS::S3::Bucket", "Tags", RawProperty::Present(wrap(8)),),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
}

#[test]
fn iac_i13_preserves_source_literals_and_rejects_classified_unresolved_values() {
    assert_eq!(
        parse_declared_value(
            "AWS::IAM::Policy",
            "Resource",
            RawProperty::Present(RawValue::string(String::from(
                "arn:aws:s3:::bucket/home/${aws:username}/*",
            ))),
        ),
        ConfiguredValue::Known(DeclaredValue::String(String::from(
            "arn:aws:s3:::bucket/home/${aws:username}/*",
        )))
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::unresolved_expression(
                UnknownReason::UnsupportedExpression,
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:ssm:/myapp/ami:1}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::string(String::from("${var.ami_id}"))),
        ),
        ConfiguredValue::Known(DeclaredValue::String(String::from("${var.ami_id}")))
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::terraform_expression("${var.ami_id}")),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::terraform_expression(
                "${join(\"-\", [var.name, var.region])}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::terraform_expression("$${var.ami_id}")),
        ),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::terraform_expression("${var.ami_id")),
        ),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:ssm:/myapp/ami:1}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:secretsmanager:my-secret:SecretString:password}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:secretsmanager:MySecret:SecretString::AWSPREVIOUS}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::string(String::from(
                "{{resolve:ssm:/myapp/ami:1}}",
            ))),
        ),
        ConfiguredValue::Known(DeclaredValue::String(String::from(
            "{{resolve:ssm:/myapp/ami:1}}",
        )))
    );
    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:ssm::bad}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Name",
            RawProperty::Present(RawValue::string(String::from("cost $5"))),
        ),
        ConfiguredValue::Known(DeclaredValue::String(String::from("cost $5")))
    );

    assert_eq!(
        parse_declared_value(
            "AWS::EC2::Instance",
            "ImageId",
            RawProperty::Present(RawValue::cloudformation_dynamic_reference(
                "{{resolve:secretsmanager:MySecret::::}}",
            )),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    for malformed in [
        "{{resolve:ssm:/app:bad}}",
        "{{resolve:ssm-secure:/app:1x}}",
        "{{resolve:secretsmanager:MySecret:SecretBinary}}",
    ] {
        assert_eq!(
            parse_declared_value(
                "AWS::EC2::Instance",
                "ImageId",
                RawProperty::Present(RawValue::cloudformation_dynamic_reference(malformed)),
            ),
            ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration),
            "{malformed}"
        );
    }
    for key in ["Fn::Sub", "Fn::GetAtt", "Ref", "Condition"] {
        let mut expression = BTreeMap::new();
        let _previous = expression.insert(
            String::from(key),
            RawValue::unresolved_expression(UnknownReason::UnsupportedExpression),
        );
        assert_eq!(
            parse_declared_value(
                "AWS::S3::Bucket",
                "Name",
                RawProperty::Present(RawValue::object(expression)),
            ),
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        );
    }

    let mut condition = BTreeMap::new();
    let _previous = condition.insert(
        String::from("Condition"),
        RawValue::object(BTreeMap::from([(
            String::from("StringEquals"),
            RawValue::string(String::from("s3:prefix")),
        )])),
    );
    let _next_previous = condition.insert(
        String::from("Effect"),
        RawValue::string(String::from("Allow")),
    );
    assert_eq!(
        parse_declared_value(
            "AWS::IAM::Policy",
            "Statement",
            RawProperty::Present(RawValue::object(condition.clone())),
        ),
        ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([
            (
                String::from("Condition"),
                ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([(
                    String::from("StringEquals"),
                    ConfiguredValue::Known(DeclaredValue::String(String::from("s3:prefix"))),
                )]))),
            ),
            (
                String::from("Effect"),
                ConfiguredValue::Known(DeclaredValue::String(String::from("Allow"))),
            ),
        ])))
    );
    assert_eq!(
        parse_declared_value(
            "AWS::IAM::Policy",
            "Statement",
            RawProperty::Present(RawValue::sensitive(Box::new(RawValue::object(condition)))),
        ),
        ConfiguredValue::Known(DeclaredValue::Sensitive)
    );
}

#[test]
fn iac_i13_propagates_nested_unknowns_without_publishing_partial_values() {
    let mut object = BTreeMap::new();
    let _previous = object.insert(String::from("Known"), RawValue::boolean(true));
    let _converted_previous =
        object.insert(String::from("Unknown"), RawValue::unsupported_expression());
    let object_result = parse_declared_value(
        "AWS::S3::Bucket",
        "Tags",
        RawProperty::Present(RawValue::object(object)),
    );
    let array_result = parse_declared_value(
        "AWS::S3::Bucket",
        "Tags",
        RawProperty::Present(RawValue::array(
            vec![RawValue::boolean(true), RawValue::unsupported_expression()].into_boxed_slice(),
        )),
    );
    assert_eq!(
        object_result,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        array_result,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
}

#[test]
fn iac_i13_retains_numbers_and_nested_nulls_and_preserves_string_whitespace() {
    let mut nested = BTreeMap::new();
    let _previous = nested.insert(
        String::from("Count"),
        RawValue::number(serde_json::Number::from(42)),
    );
    let _converted_previous = nested.insert(String::from("Optional"), RawValue::null());
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Settings",
            RawProperty::Present(RawValue::object(nested)),
        ),
        ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([
            (
                String::from("Count"),
                ConfiguredValue::Known(DeclaredValue::Number(serde_json::Number::from(42))),
            ),
            (String::from("Optional"), ConfiguredValue::ExplicitNull),
        ])))
    );
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Name",
            RawProperty::Present(RawValue::string(String::from("  exact text  "))),
        ),
        ConfiguredValue::Known(DeclaredValue::String(String::from("  exact text  ")))
    );
}

#[test]
fn iac_i13_preserves_sensitive_null_and_propagates_sensitive_unknown() {
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Secret",
            RawProperty::Present(RawValue::sensitive(Box::new(RawValue::null()))),
        ),
        ConfiguredValue::Known(DeclaredValue::SensitiveNull)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Secret",
            RawProperty::Present(RawValue::sensitive(Box::new(
                RawValue::unsupported_expression(),
            ))),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
}

#[test]
fn iac_i13_public_pulumi_preview_preserves_nested_sensitive_null_and_value()
-> Result<(), Box<dyn std::error::Error>> {
    let secret = |value: serde_json::Value| {
        serde_json::json!({
            "4dabf18193072939515e22adb298388d": "1b47061264138c4ac30d75fd1eb44270",
            "plaintext": value.to_string(),
        })
    };
    let pulumi = serde_json::to_vec(&serde_json::json!({
        "version": 3,
        "deployment": {
            "resources": [{
                "urn": "urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket",
                "type": "aws:s3/bucket:Bucket",
                "inputs": {
                    "nested_null": secret(secret(serde_json::Value::Null)),
                    "nested_value": secret(secret(serde_json::json!("private-value"))),
                },
            }],
        },
    }))?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&pulumi))?;
    let [preview] = previews.as_ref() else {
        return Err("expected one Pulumi preview".into());
    };
    assert_eq!(
        preview.configuration().property("nested_null"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::SensitiveNull))
    );
    assert_eq!(
        preview.configuration().property("nested_value"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );
    assert!(!format!("{previews:?}").contains("private-value"));
    Ok(())
}

#[test]
fn iac_i13_public_pulumi_preview_enforces_consecutive_wrapper_depth_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let secret = |value: serde_json::Value| {
        serde_json::json!({
            "4dabf18193072939515e22adb298388d": "1b47061264138c4ac30d75fd1eb44270",
            "plaintext": value.to_string(),
        })
    };
    let export = |inputs: serde_json::Value| {
        serde_json::to_vec(&serde_json::json!({
            "version": 3,
            "deployment": {
                "resources": [{
                    "urn": "urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket",
                    "type": "aws:s3/bucket:Bucket",
                    "inputs": inputs,
                }],
            },
        }))
    };
    let within_cutoff = (0..7).fold(serde_json::json!(true), |value, _| secret(value));
    let accepted = export(serde_json::json!({ "wrapped": within_cutoff }))?;
    let pulumi_accepted =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&accepted))?;
    let [preview] = pulumi_accepted.as_ref() else {
        return Err("expected one Pulumi preview within the wrapper cutoff".into());
    };
    assert_eq!(
        preview.configuration().property("wrapped"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );

    let beyond_cutoff = (0..8).fold(serde_json::json!(true), |value, _| secret(value));
    let over_limit = export(serde_json::json!({ "wrapped": beyond_cutoff }))?;
    let inner_over_limit =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&over_limit))?;
    let [preview_ref] = inner_over_limit.as_ref() else {
        return Err("expected one Pulumi preview beyond the wrapper cutoff".into());
    };
    assert_eq!(
        preview_ref.configuration().property("wrapped"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::NestingLimitExceeded
        ))
    );

    let recovered = export(serde_json::json!({ "recovered": true }))?;
    let inner_recovered =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&recovered))?;
    let [declared_preview] = inner_recovered.as_ref() else {
        return Err("expected one recovered Pulumi preview".into());
    };
    assert_eq!(
        declared_preview.configuration().property("recovered"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    Ok(())
}
#[test]
fn iac_i13_retains_nested_sensitive_null_and_suppresses_unknown_siblings() {
    let mut fields = BTreeMap::new();
    let _previous = fields.insert(
        String::from("NullSecret"),
        RawValue::sensitive(Box::new(RawValue::null())),
    );
    let _next_previous = fields.insert(
        String::from("ValueSecret"),
        RawValue::sensitive(Box::new(RawValue::number(serde_json::Number::from(17)))),
    );
    let parsed = parse_declared_value(
        "AWS::S3::Bucket",
        "Secrets",
        RawProperty::Present(RawValue::object(fields)),
    );
    assert_eq!(
        parsed,
        ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([
            (
                String::from("NullSecret"),
                ConfiguredValue::Known(DeclaredValue::SensitiveNull),
            ),
            (
                String::from("ValueSecret"),
                ConfiguredValue::Known(DeclaredValue::Sensitive),
            ),
        ])))
    );

    let with_unknown_sibling = parse_declared_value(
        "AWS::S3::Bucket",
        "Secrets",
        RawProperty::Present(RawValue::array(
            vec![
                RawValue::sensitive(Box::new(RawValue::null())),
                RawValue::unsupported_expression(),
            ]
            .into_boxed_slice(),
        )),
    );
    assert_eq!(
        with_unknown_sibling,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
}

#[test]
fn iac_i13_rejects_nesting_overflow_inside_sensitive_payload() {
    let nested = (0..7).fold(RawValue::boolean(true), |value, _| {
        RawValue::array(vec![value].into_boxed_slice())
    });
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Secret",
            RawProperty::Present(RawValue::sensitive(Box::new(nested))),
        ),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
}

#[test]
fn iac_i13_marks_direct_unsupported_and_invalid_context_values() {
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Name",
            RawProperty::Present(RawValue::unsupported_expression()),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        parse_declared_value("", "Name", RawProperty::Absent),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
    assert_eq!(
        parse_declared_value("AWS::S3::Bucket", "Tags..Owner", RawProperty::Absent),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
}

#[test]
fn iac_i13_normalizes_configured_property_map_with_exact_lookup_states()
-> Result<(), Box<dyn std::error::Error>> {
    let properties = BTreeMap::from([
        (
            String::from(" Name "),
            RawValue::string(String::from("bucket-name")),
        ),
        (String::from("Encryption.Enabled"), RawValue::boolean(true)),
        (String::from("Versioning.Status"), RawValue::null()),
        (String::from("Policy"), RawValue::unsupported_expression()),
    ]);
    let declaration = normalize_declared_configuration(" AWS::S3::Bucket ", properties)?;

    assert_eq!(declaration.resource_type(), "AWS::S3::Bucket");
    assert_eq!(
        declaration.property("Name")?,
        DeclaredPropertyValue::Known(&DeclaredValue::String(String::from("bucket-name")))
    );
    assert_eq!(
        declaration.property(" Encryption . Enabled ")?,
        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))
    );
    assert_eq!(
        declaration.property("Versioning.Status")?,
        DeclaredPropertyValue::ExplicitNull
    );
    assert_eq!(
        declaration.property("Policy")?,
        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        declaration.property("Missing")?,
        DeclaredPropertyValue::Absent
    );
    assert_eq!(
        declaration.property("  "),
        Err(DeclaredConfigError::InvalidPropertyPath)
    );
    Ok(())
}

#[test]
fn iac_i13_rejects_property_paths_that_collide_after_normalization() {
    let properties = BTreeMap::from([
        (
            String::from("Tags.Owner"),
            RawValue::string(String::from("team")),
        ),
        (
            String::from(" Tags . Owner "),
            RawValue::string(String::from("other")),
        ),
    ]);
    assert_eq!(
        normalize_declared_configuration("AWS::S3::Bucket", properties),
        Err(DeclaredConfigError::DuplicatePropertyPath)
    );
}

#[test]
fn iac_i13_retains_the_exact_supported_configuration_tree() {
    let raw = RawValue::object(BTreeMap::from([
        (
            String::from("Nested"),
            RawValue::array(
                vec![
                    RawValue::boolean(false),
                    RawValue::null(),
                    RawValue::object(BTreeMap::from([(
                        String::from("Count"),
                        RawValue::number(serde_json::Number::from(42)),
                    )])),
                ]
                .into_boxed_slice(),
            ),
        ),
        (
            String::from("Condition"),
            RawValue::object(BTreeMap::from([(
                String::from("StringEquals"),
                RawValue::string(String::from("s3:prefix")),
            )])),
        ),
        (
            String::from("Effect"),
            RawValue::string(String::from("Allow")),
        ),
    ]));
    assert_eq!(
        parse_declared_value("AWS::IAM::Policy", "Statement", RawProperty::Present(raw),),
        ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([
            (
                String::from("Condition"),
                ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([(
                    String::from("StringEquals"),
                    ConfiguredValue::Known(DeclaredValue::String(String::from("s3:prefix"))),
                )]))),
            ),
            (
                String::from("Effect"),
                ConfiguredValue::Known(DeclaredValue::String(String::from("Allow"))),
            ),
            (
                String::from("Nested"),
                ConfiguredValue::Known(DeclaredValue::Array(
                    vec![
                        ConfiguredValue::Known(DeclaredValue::Boolean(false)),
                        ConfiguredValue::ExplicitNull,
                        ConfiguredValue::Known(DeclaredValue::Object(BTreeMap::from([(
                            String::from("Count"),
                            ConfiguredValue::Known(DeclaredValue::Number(
                                serde_json::Number::from(42),
                            )),
                        )]))),
                    ]
                    .into_boxed_slice(),
                )),
            ),
        ])))
    );
}

#[test]
fn iac_i13_sensitive_depth_accepts_six_levels_and_rejects_seven() {
    let wrap = |depth| {
        (0..depth).fold(RawValue::boolean(true), |value, _| {
            RawValue::array(vec![value].into_boxed_slice())
        })
    };
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Secret",
            RawProperty::Present(RawValue::sensitive(Box::new(wrap(6)))),
        ),
        ConfiguredValue::Known(DeclaredValue::Sensitive)
    );
    assert_eq!(
        parse_declared_value(
            "AWS::S3::Bucket",
            "Secret",
            RawProperty::Present(RawValue::sensitive(Box::new(wrap(7)))),
        ),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
}

#[test]
fn iac_i13_enforces_resource_grammar_and_configuration_budgets()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        normalize_declared_property("AWS::S3::\nBucket", "Name", RawProperty::Absent,),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_property("AWS:::S3::Bucket", "Name", RawProperty::Absent,),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_property("aws:s3/bucket:Bucket", "Name", RawProperty::Absent,)
            .map(|declared| declared.resource_type().to_owned()),
        Ok(String::from("aws:s3/bucket:Bucket"))
    );
    assert_eq!(
        normalize_declared_property(" aws_桶-é ", "Name", RawProperty::Absent,)
            .map(|declared| declared.resource_type().to_owned()),
        Ok(String::from("aws_桶-é"))
    );
    assert_eq!(
        normalize_declared_property("AWS::S3::Bucket", "Tags.Owner\u{0007}", RawProperty::Absent,),
        Err(DeclaredConfigError::InvalidPropertyPath)
    );

    assert_eq!(
        normalize_declared_property("aws_桶--é", "Name", RawProperty::Absent)
            .map(|declared| declared.resource_type().to_owned()),
        Ok(String::from("aws_桶--é"))
    );
    let oversized_aggregate = normalize_declared_configuration(
        "AWS::S3::Bucket",
        BTreeMap::from([(
            String::from("Values"),
            RawValue::array_from_iter((0..4096).map(|_| RawValue::boolean(true))),
        )]),
    )
    .expect("single configured property has a bounded map size");
    assert_eq!(
        oversized_aggregate.property("Values"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::ValueLimitExceeded
        ))
    );
    const CONFIGURATION_BYTE_LIMIT: usize = 16 * 1024;
    let property_name = "Value";
    let exact_value_bytes = CONFIGURATION_BYTE_LIMIT - property_name.len();
    let exact_limit = normalize_declared_configuration(
        "AWS::S3::Bucket",
        BTreeMap::from([(
            String::from(property_name),
            RawValue::string("x".repeat(exact_value_bytes)),
        )]),
    )?;
    assert!(matches!(
        exact_limit.property(property_name),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
            if value.len() == exact_value_bytes && value.bytes().all(|byte| byte == b'x')
    ));
    assert_eq!(
        normalize_declared_configuration(
            "AWS::S3::Bucket",
            BTreeMap::from([(
                String::from(property_name),
                RawValue::string("x".repeat(exact_value_bytes + 1)),
            )]),
        ),
        Err(DeclaredConfigError::ConfigurationLimitExceeded)
    );

    let oversized = BTreeMap::from([
        (
            String::from("First"),
            RawValue::string("a".repeat(9 * 1024)),
        ),
        (
            String::from("Second"),
            RawValue::string("b".repeat(9 * 1024)),
        ),
    ]);
    assert_eq!(
        normalize_declared_configuration("AWS::S3::Bucket", oversized),
        Err(DeclaredConfigError::ConfigurationLimitExceeded)
    );

    let too_many_properties = (0..4097)
        .map(|index| (format!("Property{index}"), RawValue::boolean(true)))
        .collect();
    assert_eq!(
        normalize_declared_configuration("AWS::S3::Bucket", too_many_properties),
        Err(DeclaredConfigError::TooManyProperties)
    );
    Ok(())
}

#[test]
fn iac_i13_rejects_invalid_declaration_paths() {
    assert_eq!(
        normalize_declared_property("  ", "Name", RawProperty::Absent),
        Err(DeclaredConfigError::EmptyResourceType)
    );
    assert_eq!(
        normalize_declared_property("AWS::S3::Bucket", "Tags..Owner", RawProperty::Absent),
        Err(DeclaredConfigError::InvalidPropertyPath)
    );
    assert_eq!(
        normalize_declared_property("AWS::S3::Bucket", "", RawProperty::Absent),
        Err(DeclaredConfigError::InvalidPropertyPath)
    );
}

fn supported_value_strategy() -> impl Strategy<Value = (RawValue, ConfiguredValue)> {
    let object_key = prop_oneof![
        Just(String::from("Setting")),
        Just(String::from("Owner")),
        Just(String::from("Public")),
        Just(String::from("Count")),
        "[A-Z]{1,5}".prop_map(String::from),
    ];
    let leaves = prop_oneof![
        Just((RawValue::null(), ConfiguredValue::ExplicitNull)),
        any::<bool>().prop_map(|value| {
            (
                RawValue::boolean(value),
                ConfiguredValue::Known(DeclaredValue::Boolean(value)),
            )
        }),
        any::<i64>().prop_map(|value| {
            let number = serde_json::Number::from(value);
            (
                RawValue::number(number.clone()),
                ConfiguredValue::Known(DeclaredValue::Number(number)),
            )
        }),
        "[A-Za-z0-9 _-]{0,8}".prop_map(|value| {
            (
                RawValue::string(value.clone()),
                ConfiguredValue::Known(DeclaredValue::String(value)),
            )
        }),
    ];
    leaves.prop_recursive(3, 64, 4, move |inner| {
        let arrays = prop::collection::vec(inner.clone(), 0..4).prop_map(|values| {
            let (raw, expected): (Vec<RawValue>, Vec<ConfiguredValue>) = values.into_iter().unzip();
            (
                RawValue::array(raw.into_boxed_slice()),
                ConfiguredValue::Known(DeclaredValue::Array(expected.into_boxed_slice())),
            )
        });
        let objects = prop::collection::btree_map(object_key.clone(), inner.clone(), 0..4)
            .prop_map(|values| {
                let (raw, expected): (
                    BTreeMap<String, RawValue>,
                    BTreeMap<String, ConfiguredValue>,
                ) = values
                    .into_iter()
                    .map(|(key, (raw, expected))| ((key.clone(), raw), (key, expected)))
                    .unzip();
                (
                    RawValue::object(raw),
                    ConfiguredValue::Known(DeclaredValue::Object(expected)),
                )
            });
        let sensitive = inner.prop_map(|(raw, expected)| {
            let sensitive = match expected {
                ConfiguredValue::ExplicitNull
                | ConfiguredValue::Known(DeclaredValue::SensitiveNull) => {
                    ConfiguredValue::Known(DeclaredValue::SensitiveNull)
                }
                _ => ConfiguredValue::Known(DeclaredValue::Sensitive),
            };
            (RawValue::sensitive(Box::new(raw)), sensitive)
        });
        prop_oneof![arrays, objects, sensitive]
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]
    #[test]
    fn iac_i13_supported_trees_publish_exact_values((raw, expected) in supported_value_strategy()) {
        let result = parse_declared_value(
            "AWS::S3::Bucket",
            "Config",
            RawProperty::Present(raw),
        );
        prop_assert_eq!(result, expected);
    }

    #[test]
    fn iac_i13_unknown_leaf_prevents_partial_publication(
        (raw, _) in supported_value_strategy(),
        first in any::<bool>(),
        object in any::<bool>(),
        sensitive in any::<bool>(),
    ) {
        let unknown = RawValue::unsupported_expression();
        let (left, right) = if first { (unknown, raw) } else { (raw, unknown) };
        let tree = if object {
            RawValue::object(BTreeMap::from([("A".into(), left), ("B".into(), right)]))
        } else {
            RawValue::array(Box::new([left, right]))
        };
        let property = if sensitive { RawValue::sensitive(Box::new(tree)) } else { tree };
        prop_assert_eq!(
            parse_declared_value("AWS::S3::Bucket", "Config", RawProperty::Present(property)),
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]
    #[test]
    fn iac_i13_retains_every_supported_scalar_string(value in "[A-Za-z0-9_-]{0,32}") {
        let result = parse_declared_value(
            "AWS::S3::Bucket",
            "Versioning.Status",
            RawProperty::Present(RawValue::string(value.clone())),
        );
        prop_assert_eq!(
            result,
            ConfiguredValue::Known(DeclaredValue::String(value)),
        );
    }
}
