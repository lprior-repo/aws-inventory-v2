use super::{CDK_MANIFEST, PULUMI_URN};
use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_resources::TemplateError;
use inventory_assessment::iac::declared_config::{
    ConfiguredValue, DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
    DeclaredConfigPreviewInput, DeclaredConfiguration, DeclaredPropertyValue, DeclaredValue,
    UnknownReason, preview_declared_configurations,
};
use inventory_assessment::iac::pulumi_export::PulumiError;
use inventory_assessment::iac::terraform_state::TfStateError;
use serde_json::Number;
use std::error::Error;

const ENABLED: &str = r#"{"enabled":true}"#;

#[derive(Clone, Copy, Debug)]
enum Source {
    CloudFormation,
    Cdk,
    Terraform,
    OpenTofu,
    Pulumi,
}

impl Source {
    const ALL: [Self; 5] = [
        Self::CloudFormation,
        Self::Cdk,
        Self::Terraform,
        Self::OpenTofu,
        Self::Pulumi,
    ];

    const CONFIGURED: [Self; 3] = [Self::CloudFormation, Self::Cdk, Self::Pulumi];

    fn preview(
        self,
        bytes: &[u8],
    ) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
        let files = [ArtifactFile {
            path: "template.json",
            bytes,
        }];
        let input = match self {
            Self::CloudFormation => DeclaredConfigPreviewInput::CloudFormation(bytes),
            Self::Cdk => DeclaredConfigPreviewInput::Cdk {
                manifest: CDK_MANIFEST,
                files: &files,
            },
            Self::Terraform => DeclaredConfigPreviewInput::Terraform(bytes),
            Self::OpenTofu => DeclaredConfigPreviewInput::OpenTofu(bytes),
            Self::Pulumi => DeclaredConfigPreviewInput::Pulumi(bytes),
        };
        preview_declared_configurations(input)
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::CloudFormation | Self::Cdk => "AWS::S3::Bucket",
            Self::Terraform | Self::OpenTofu => "aws_s3_bucket",
            Self::Pulumi => "aws:s3/bucket:Bucket",
        }
    }

    fn document(self, resource_type: &str, properties: &str) -> String {
        match self {
            Self::CloudFormation | Self::Cdk => format!(
                r#"{{"Resources":{{"Bucket":{{"Type":"{resource_type}","Properties":{properties}}}}}}}"#,
            ),
            Self::Terraform | Self::OpenTofu => state_document(resource_type, properties, ""),
            Self::Pulumi => format!(
                r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{PULUMI_URN}","type":"{resource_type}","inputs":{properties}}}]}}}}"#,
            ),
        }
    }

    fn configuration(
        self,
        previews: &[DeclaredConfigPreview],
    ) -> Result<&DeclaredConfiguration, Box<dyn Error>> {
        let [preview] = previews else {
            return Err(format!("{self:?}: expected one preview, got {}", previews.len()).into());
        };
        let id = match self {
            Self::CloudFormation => "Bucket",
            Self::Cdk => "Stack/Bucket",
            Self::Terraform | Self::OpenTofu => "aws_s3_bucket.bucket[0]",
            Self::Pulumi => PULUMI_URN,
        };
        assert_eq!(preview.declaration_id(), id, "{self:?}");
        assert_eq!(
            preview.configuration().resource_type(),
            self.resource_type(),
            "{self:?}"
        );
        Ok(preview.configuration())
    }

    fn malformed_error(self) -> DeclaredConfigPreviewError {
        match self {
            Self::CloudFormation => {
                DeclaredConfigPreviewError::CloudFormation(TemplateError::MalformedJson)
            }
            Self::Cdk => DeclaredConfigPreviewError::CdkTemplate(TemplateError::MalformedJson),
            Self::Terraform | Self::OpenTofu | Self::Pulumi => {
                DeclaredConfigPreviewError::MalformedSource
            }
        }
    }

    fn enabled_document_nodes(self) -> usize {
        match self {
            Self::CloudFormation | Self::Cdk => 6,
            Self::Terraform | Self::OpenTofu => 17,
            Self::Pulumi => 9,
        }
    }
}

fn state_document(resource_type: &str, attributes: &str, instance_fields: &str) -> String {
    format!(
        r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"{resource_type}","name":"bucket","provider":"hashicorp/aws","instances":[{{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{attributes}{instance_fields}}}]}}]}}"#,
    )
}

fn state_document_with_instances(resource_type: &str, instances: &str) -> String {
    format!(
        r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"{resource_type}","name":"bucket","provider":"hashicorp/aws","instances":[{instances}]}}]}}"#,
    )
}

fn assert_boolean_property(
    source: Source,
    configuration: &DeclaredConfiguration,
    property: &str,
    expected: bool,
) {
    let actual = configuration.property(property);
    match source {
        Source::Terraform | Source::OpenTofu => assert_eq!(
            actual,
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: state does not establish configured {property}"
        ),
        Source::CloudFormation | Source::Cdk | Source::Pulumi => assert_eq!(
            actual,
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(
                expected
            ))),
            "{source:?}: declared {property}"
        ),
    }
}

fn assert_enabled(source: Source, configuration: &DeclaredConfiguration) {
    assert_boolean_property(source, configuration, "enabled", true);
}

#[test]
fn iac_i13_preview_invalid_resource_type_rejects_after_success_and_recovers()
-> Result<(), Box<dyn Error>> {
    let oversized = "a".repeat(257);
    for source in Source::ALL {
        let (invalid_type, expected) = match source {
            Source::CloudFormation => (
                "Bucket",
                DeclaredConfigPreviewError::CloudFormation(TemplateError::InvalidResourceType),
            ),
            Source::Cdk => (
                "Bucket",
                DeclaredConfigPreviewError::CdkTemplate(TemplateError::InvalidResourceType),
            ),
            Source::Terraform => (
                oversized.as_str(),
                DeclaredConfigPreviewError::Terraform(TfStateError::InvalidIdentity),
            ),
            Source::OpenTofu => (
                oversized.as_str(),
                DeclaredConfigPreviewError::OpenTofu(TfStateError::InvalidIdentity),
            ),
            Source::Pulumi => (
                "Bucket",
                DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidType),
            ),
        };
        let valid = source.document(source.resource_type(), ENABLED);
        let accepted = source.preview(valid.as_bytes())?;
        assert_enabled(source, source.configuration(&accepted)?);
        let rejected = source.document(invalid_type, ENABLED);
        assert_eq!(
            source.preview(rejected.as_bytes()),
            Err(expected),
            "{source:?}"
        );
        assert_eq!(source.preview(valid.as_bytes()), Ok(accepted), "{source:?}");
    }
    Ok(())
}

#[test]
fn iac_i13_preview_rejects_malformed_number_syntax_and_trailing_bytes() -> Result<(), Box<dyn Error>>
{
    for source in Source::ALL {
        let mut valid = source.document(source.resource_type(), ENABLED);
        let accepted = source.preview(valid.as_bytes())?;
        assert_enabled(source, source.configuration(&accepted)?);
        let malformed = source.document(source.resource_type(), r#"{"enabled":1e+}"#);
        assert_eq!(
            source.preview(malformed.as_bytes()),
            Err(source.malformed_error()),
            "{source:?}: incomplete exponent"
        );
        valid.push('!');
        assert_eq!(
            source.preview(valid.as_bytes()),
            Err(source.malformed_error()),
            "{source:?}: trailing bytes"
        );
        assert_eq!(valid.pop(), Some('!'));
        assert_eq!(source.preview(valid.as_bytes()), Ok(accepted), "{source:?}");
    }
    Ok(())
}

#[test]
fn iac_i13_preview_accepts_4096_json_nodes_and_rejects_4097() -> Result<(), Box<dyn Error>> {
    const LIMIT: usize = 4_096;
    const ARRAY_AND_FIRST_NULL: usize = 2;
    const REPEATED_NULL_END: usize = LIMIT - ARRAY_AND_FIRST_NULL;
    const NULL_ELEMENT: &str = ",null";
    const PADDING_CAPACITY: usize = LIMIT * NULL_ELEMENT.len();
    for source in Source::ALL {
        let mut document = source.document(source.resource_type(), ENABLED);
        document.reserve(PADDING_CAPACITY);
        assert_eq!(document.pop(), Some('}'));
        document.push_str(r#","ignored":[null"#);
        for _ in source.enabled_document_nodes()..REPEATED_NULL_END {
            document.push_str(NULL_ELEMENT);
        }
        document.push_str("]}");
        let accepted = source.preview(document.as_bytes())?;
        assert_enabled(source, source.configuration(&accepted)?);

        assert_eq!(document.pop(), Some('}'));
        assert_eq!(document.pop(), Some(']'));
        document.push_str(",null]}");
        assert_eq!(
            source.preview(document.as_bytes()),
            Err(DeclaredConfigPreviewError::InputLimitExceeded),
            "{source:?}: 4097 nodes"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_preview_accepts_seven_nested_levels_for_declared_input_sources()
-> Result<(), Box<dyn Error>> {
    let expected = (0..7).fold(DeclaredValue::Boolean(true), |value, _| {
        DeclaredValue::Array(vec![ConfiguredValue::Known(value)].into_boxed_slice())
    });
    for source in Source::CONFIGURED {
        for (depth, expected_value) in [
            (7, DeclaredPropertyValue::Known(&expected)),
            (
                8,
                DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded),
            ),
        ] {
            let nested = format!("{}true{}", "[".repeat(depth), "]".repeat(depth));
            let properties = format!(r#"{{"nested":{nested}}}"#);
            let document = source.document(source.resource_type(), &properties);
            let previews = source.preview(document.as_bytes())?;
            assert_eq!(
                source.configuration(&previews)?.property("nested"),
                Ok(expected_value),
                "{source:?}: nesting depth {depth}"
            );
        }
    }
    Ok(())
}

#[test]
fn iac_i13_nested_previews_preserve_integer_and_unsupported_expression_reasons()
-> Result<(), Box<dyn Error>> {
    let nested_integer = DeclaredValue::Object(std::collections::BTreeMap::from([(
        String::from("count"),
        ConfiguredValue::Known(DeclaredValue::Number(Number::from(7))),
    )]));

    for source in Source::CONFIGURED {
        let accepted_document = source.document(
            source.resource_type(),
            r#"{"settings":{"count":7},"enabled":true}"#,
        );
        let accepted = source.preview(accepted_document.as_bytes())?;
        let accepted_configuration = source.configuration(&accepted)?;
        assert_eq!(
            accepted_configuration.property("settings"),
            Ok(DeclaredPropertyValue::Known(&nested_integer)),
            "{source:?}: nested integer remains typed"
        );
        assert_eq!(
            accepted_configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: known sibling remains declared"
        );

        let encoded_expression = match source {
            Source::CloudFormation | Source::Cdk => r#"{"nested":{"Fn::Join":["",["a","b"]]}}"#,
            Source::Pulumi => {
                r#"{"nested":{"4dabf18193072939515e22adb298388d":"d0e6a833031e9bbcd3f4e8bde6ca49a4","known":false}}"#
            }
            Source::Terraform | Source::OpenTofu => continue,
        };
        let unsupported_document = source.document(
            source.resource_type(),
            &format!(
                r#"{{"settings":{{"count":7}},"computed":{encoded_expression},"enabled":true}}"#
            ),
        );
        let unsupported = source.preview(unsupported_document.as_bytes())?;
        let unsupported_configuration = source.configuration(&unsupported)?;
        assert_eq!(
            unsupported_configuration.property("settings"),
            Ok(DeclaredPropertyValue::Known(&nested_integer)),
            "{source:?}: supported nested integer survives an unsupported sibling"
        );
        assert_eq!(
            unsupported_configuration.property("computed"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: nested encoded expression has the exact unknown reason"
        );
        assert_eq!(
            unsupported_configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: unrelated known sibling remains declared"
        );
        assert_eq!(
            source.preview(unsupported_document.as_bytes()),
            Ok(unsupported.clone()),
            "{source:?}: repeated unsupported preview preserves its reason"
        );
        assert_eq!(
            source.preview(accepted_document.as_bytes()),
            Ok(accepted),
            "{source:?}: accepted nested scalar recovers after unsupported input"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_preview_rejects_a_malformed_late_batch_row_and_recovers() -> Result<(), Box<dyn Error>> {
    let malformed_template = br#"{"Resources":{"First":{"Type":"AWS::S3::Bucket","Properties":{"enabled":true}},"Second":{"Type":"AWS::S3::Bucket","Properties":{"Settings.Value":true,"Settings . Value":false}}}}"#;
    let malformed_state = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{"enabled":true}},{"index_key":1,"schema_version":0,"id":"bucket-2","attributes":[]}]}]}"#;
    let malformed_pulumi = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::first","type":"aws:s3/bucket:Bucket","custom":true,"inputs":{"enabled":true}},{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::second","type":"aws:s3/bucket:Bucket","custom":true,"inputs":{"Settings.Value":true,"Settings . Value":false}}]}}"#;
    for source in Source::ALL {
        let expected_error = match source {
            Source::Terraform => Err(DeclaredConfigPreviewError::Terraform(
                TfStateError::MalformedState,
            )),
            Source::OpenTofu => Err(DeclaredConfigPreviewError::OpenTofu(
                TfStateError::MalformedState,
            )),
            Source::CloudFormation | Source::Cdk | Source::Pulumi => {
                Err(DeclaredConfigPreviewError::Configuration(
                    DeclaredConfigError::DuplicatePropertyPath,
                ))
            }
        };
        let valid = source.document(source.resource_type(), ENABLED);
        let accepted = source.preview(valid.as_bytes())?;
        assert_enabled(source, source.configuration(&accepted)?);

        let rejected = match source {
            Source::CloudFormation | Source::Cdk => source.preview(malformed_template),
            Source::Terraform | Source::OpenTofu => source.preview(malformed_state),
            Source::Pulumi => source.preview(malformed_pulumi),
        };
        assert_eq!(rejected, expected_error, "{source:?}: malformed late row");

        let recovered = source.document(source.resource_type(), r#"{"enabled":false}"#);
        let previews = source.preview(recovered.as_bytes())?;
        assert_eq!(
            source.configuration(&previews)?.property("enabled"),
            if matches!(source, Source::Terraform | Source::OpenTofu) {
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression,
                ))
            } else {
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false)))
            },
            "{source:?}: changed result must recover after malformed batch"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_cloudformation_transform_properties_are_malformed_and_nested_intrinsics_unknown()
-> Result<(), Box<dyn Error>> {
    for source in [Source::CloudFormation, Source::Cdk] {
        let valid = source.document(source.resource_type(), ENABLED);
        let accepted = source.preview(valid.as_bytes())?;
        assert_eq!(
            source.configuration(&accepted)?.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: declared scalar"
        );

        let nested = source.document(
            source.resource_type(),
            r#"{"enabled":{"Fn::Join":["",["a","b"]]}}"#,
        );
        let nested_preview = source.preview(nested.as_bytes())?;
        assert_eq!(
            source.configuration(&nested_preview)?.property("enabled"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: nested intrinsic remains unknown"
        );

        let nested_transform = source.document(
            source.resource_type(),
            r#"{"enabled":true,"policy":{"Fn::Transform":{"Name":"AWS::Include","Parameters":{"Location":"source.yaml"}}}}"#,
        );
        let nested_transform_previews = source.preview(nested_transform.as_bytes())?;
        let nested_transform_configuration = source.configuration(&nested_transform_previews)?;
        assert_eq!(
            nested_transform_configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: nested property transform preserves its resource and known sibling"
        );
        assert_eq!(
            nested_transform_configuration.property("policy"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: nested property transform remains unknown"
        );

        let transformed = source.document(
            source.resource_type(),
            r#"{"Fn::Transform":{"Name":"AWS::Include","Parameters":{"Location":"source.yaml"}}}"#,
        );
        assert_eq!(
            source.preview(transformed.as_bytes()),
            Err(DeclaredConfigPreviewError::MalformedSource),
            "{source:?}: unresolved Properties transform"
        );

        let recovered = source.document(source.resource_type(), r#"{"enabled":false}"#);
        let recovered_preview = source.preview(recovered.as_bytes())?;
        assert_eq!(
            source
                .configuration(&recovered_preview)?
                .property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false))),
            "{source:?}: changed declared value recovers after transform"
        );
        assert_eq!(
            source.preview(recovered.as_bytes()),
            Ok(recovered_preview),
            "{source:?}: repeated good preview remains recovered"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_cloudformation_root_transform_rejects_and_recovers() -> Result<(), Box<dyn Error>> {
    for source in [Source::CloudFormation, Source::Cdk] {
        let root_transform = format!(
            r#"{{"Transform":"AWS::Serverless-2016-10-31","Resources":{{"Bucket":{{"Type":"{}","Properties":{{"enabled":true}}}}}}}}"#,
            source.resource_type()
        );
        assert_eq!(
            source.preview(root_transform.as_bytes()),
            Err(DeclaredConfigPreviewError::MalformedSource),
            "{source:?}: unresolved root Transform"
        );

        for expected in [false, true] {
            let properties = format!(r#"{{"enabled":{expected}}}"#);
            let recovered = source.document(source.resource_type(), &properties);
            let previews = source.preview(recovered.as_bytes())?;
            assert_eq!(
                source.configuration(&previews)?.property("enabled"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(
                    expected
                ))),
                "{source:?}: declaration recovers after root Transform"
            );
        }
    }
    Ok(())
}

#[test]
fn iac_i13_cloudformation_mixed_nested_intrinsic_invalidates_enclosing_property()
-> Result<(), Box<dyn Error>> {
    for source in [Source::CloudFormation, Source::Cdk] {
        let document = source.document(
            source.resource_type(),
            r#"{"enabled":true,"policy":{"Fn::Transform":{"Name":"AWS::Include","Parameters":{"Location":"source.yaml"}},"Version":"2012-10-17"}}"#,
        );
        let previews = source.preview(document.as_bytes())?;
        let configuration = source.configuration(&previews)?;
        assert_eq!(
            configuration.property("policy"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: mixed nested intrinsic makes its enclosing property unknown"
        );
        assert_eq!(
            configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: known sibling remains known"
        );

        let recovered = source.document(source.resource_type(), r#"{"enabled":false}"#);
        let recovered_preview = source.preview(recovered.as_bytes())?;
        assert_eq!(
            source
                .configuration(&recovered_preview)?
                .property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false))),
            "{source:?}: declaration recovers after mixed nested intrinsic"
        );
        assert_eq!(
            source.preview(recovered.as_bytes()),
            Ok(recovered_preview),
            "{source:?}: repeated good preview remains recovered"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_and_opentofu_state_only_values_are_unknown_and_recover()
-> Result<(), Box<dyn Error>> {
    for source in [Source::Terraform, Source::OpenTofu] {
        let first = state_document(
            source.resource_type(),
            r#"{"enabled":true,"id":"bucket-1","arn":"arn:aws:s3:::bucket-1","nullable":null}"#,
            "",
        );
        let accepted = source.preview(first.as_bytes())?;
        let configuration = source.configuration(&accepted)?;
        for property in ["enabled", "id", "arn", "nullable"] {
            assert_eq!(
                configuration.property(property),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: state-only {property} is not configuration"
            );
        }
        assert_eq!(
            configuration.property("omitted"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: state cannot establish an omitted property"
        );
        let empty_state = state_document(source.resource_type(), "{}", "");
        let empty_previews = source.preview(empty_state.as_bytes())?;
        let [empty_preview] = empty_previews.as_ref() else {
            return Err(format!("{source:?}: expected one empty-state preview").into());
        };
        assert_eq!(
            empty_preview.configuration().property("versioning"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: empty state cannot establish an omitted property"
        );

        let malformed = state_document(
            source.resource_type(),
            r#"{"Settings.Value":true,"Settings . Value":false}"#,
            "",
        );
        assert_eq!(
            source.preview(malformed.as_bytes()),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::DuplicatePropertyPath,
            )),
            "{source:?}: malformed state configuration"
        );

        let recovered = state_document_with_instances(
            source.resource_type(),
            r#"{"index_key":1,"schema_version":0,"id":"bucket-2","attributes":{"enabled":false,"id":"bucket-2","arn":"arn:aws:s3:::bucket-2","nullable":null}}"#,
        );
        let recovered_previews = source.preview(recovered.as_bytes())?;
        let [recovered_preview] = recovered_previews.as_ref() else {
            return Err(format!("{source:?}: expected one recovered preview").into());
        };
        assert_eq!(
            recovered_preview.declaration_id(),
            "aws_s3_bucket.bucket[1]"
        );
        for property in ["enabled", "id", "arn", "nullable"] {
            assert_eq!(
                recovered_preview.configuration().property(property),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: recovered state-only {property} remains unconfigured"
            );
        }
        assert_eq!(
            recovered_preview.configuration().property("omitted"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: changed state still cannot establish omission"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_component_preview_preserves_group_child_type() -> Result<(), Box<dyn Error>> {
    let document = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group:Parent$Group:Child::child","type":"Group:Child","custom":false,"inputs":{"enabled":true}}]}}"#;
    let previews = Source::Pulumi.preview(document)?;
    let [preview] = previews.as_ref() else {
        return Err("expected one Pulumi component preview".into());
    };
    assert_eq!(
        preview.declaration_id(),
        "urn:pulumi:dev::proj::Group:Parent$Group:Child::child"
    );
    assert_eq!(preview.configuration().resource_type(), "Group:Child");
    assert_eq!(
        preview.configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    Ok(())
}

#[test]
fn iac_i13_pulumi_custom_flag_rejects_component_type_with_typed_errors() {
    let component_type = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group:Parent$Group:Child::child","type":"Group:Child","custom":true,"inputs":{"enabled":true}}]}}"#;
    assert_eq!(
        Source::Pulumi.preview(component_type),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidUrn))
    );

    let short_type = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group::child","type":"Group","custom":true,"inputs":{"enabled":true}}]}}"#;
    assert_eq!(
        Source::Pulumi.preview(short_type),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidType))
    );
}

#[test]
fn iac_i13_pulumi_computed_placeholder_and_state_only_values_are_unknown()
-> Result<(), Box<dyn Error>> {
    const COMPUTED: &str = "04da6b54-80e4-46f7-96ec-b56ff0331ba9";
    let known_before = r#"{"value":"before"}"#;
    let computed = format!(r#"{{"value":"{COMPUTED}"}}"#);
    let known_after = r#"{"value":"after"}"#;
    let before_value = DeclaredValue::String(String::from("before"));
    let after_value = DeclaredValue::String(String::from("after"));
    let placeholder_text = DeclaredValue::String(String::from(COMPUTED));

    for source in Source::ALL {
        let before = source.document(source.resource_type(), known_before);
        let accepted = source.preview(before.as_bytes())?;
        assert_eq!(
            source.configuration(&accepted)?.property("value"),
            if matches!(source, Source::Terraform | Source::OpenTofu) {
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression,
                ))
            } else {
                Ok(DeclaredPropertyValue::Known(&before_value))
            },
            "{source:?}: source evidence before placeholder"
        );

        let computed_document = source.document(source.resource_type(), &computed);
        let previews = source.preview(computed_document.as_bytes())?;
        let value = source.configuration(&previews)?.property("value");
        match source {
            Source::Pulumi | Source::Terraform | Source::OpenTofu => assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: computed placeholder or state-only evidence"
            ),
            Source::CloudFormation | Source::Cdk => assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Known(&placeholder_text)),
                "{source:?}: placeholder text in non-Pulumi format"
            ),
        }

        let after = source.document(source.resource_type(), known_after);
        let recovered = source.preview(after.as_bytes())?;
        match source {
            Source::Terraform | Source::OpenTofu => assert_eq!(
                source.configuration(&recovered)?.property("value"),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: state does not establish configuration after placeholder"
            ),
            Source::CloudFormation | Source::Cdk | Source::Pulumi => assert_eq!(
                source.configuration(&recovered)?.property("value"),
                Ok(DeclaredPropertyValue::Known(&after_value)),
                "{source:?}: known input recovers after placeholder"
            ),
        }
    }
    Ok(())
}

#[test]
fn iac_i13_preview_unsupported_numbers_only_invalidate_the_containing_property()
-> Result<(), Box<dyn Error>> {
    let decimal = DeclaredValue::Number(Number::from_f64(0.5).ok_or("finite fixture")?);
    let zero = DeclaredValue::Number(Number::from_f64(0.0).ok_or("finite fixture")?);
    let numeric_text = DeclaredValue::String(String::from("1e400"));
    for source in Source::ALL {
        let expected_property = |explicit| match source {
            Source::Terraform | Source::OpenTofu => {
                DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression)
            }
            Source::CloudFormation | Source::Cdk | Source::Pulumi => explicit,
        };
        let valid = source.document(source.resource_type(), r#"{"scalar":0.5}"#);
        let accepted = source.preview(valid.as_bytes())?;
        assert_eq!(
            source.configuration(&accepted)?.property("scalar"),
            Ok(expected_property(DeclaredPropertyValue::Known(&decimal))),
            "{source:?}"
        );
        assert_eq!(
            source.preview(valid.as_bytes()).as_ref(),
            Ok(&accepted),
            "{source:?}"
        );
        for token in [
            "1e400",
            "-1e400",
            "1e-400",
            "18446744073709551617",
            "9007199254740993.0",
            "0.1",
        ] {
            let properties = format!(
                r#"{{"scalar":{token},"array":[0.0,{token}],"object":{{"z":{token},"a":0.0}},"zero":0.0,"exact":0.5,"nullable":null,"text":"1e400"}}"#,
            );
            let document = source.document(source.resource_type(), &properties);
            let previews = source.preview(document.as_bytes())?;
            let configuration = source.configuration(&previews)?;
            for property in ["scalar", "array", "object"] {
                assert_eq!(
                    configuration.property(property),
                    Ok(DeclaredPropertyValue::Unknown(
                        &UnknownReason::UnsupportedExpression
                    )),
                    "{source:?}: {property} with {token}"
                );
            }
            for (property, expected) in [
                ("zero", &zero),
                ("exact", &decimal),
                ("text", &numeric_text),
            ] {
                assert_eq!(
                    configuration.property(property),
                    Ok(expected_property(DeclaredPropertyValue::Known(expected))),
                    "{source:?}: {property} with {token}"
                );
            }
            assert_eq!(
                configuration.property("nullable"),
                Ok(expected_property(DeclaredPropertyValue::ExplicitNull)),
                "{source:?}: {token}"
            );
            assert_eq!(
                configuration.property("omitted"),
                Ok(expected_property(DeclaredPropertyValue::Absent)),
                "{source:?}: {token}"
            );
        }
        assert_eq!(source.preview(valid.as_bytes()), Ok(accepted), "{source:?}");
    }
    Ok(())
}

#[test]
fn iac_i13_preview_ignores_unsupported_numbers_outside_configuration() -> Result<(), Box<dyn Error>>
{
    for source in Source::ALL {
        let mut document = source.document(source.resource_type(), ENABLED);
        let accepted = source.preview(document.as_bytes())?;
        assert_enabled(source, source.configuration(&accepted)?);
        assert_eq!(document.pop(), Some('}'));
        document.push_str(r#","ignored":{"overflow":1e400,"inexact":0.1}}"#);
        assert_eq!(
            source.preview(document.as_bytes()),
            Ok(accepted),
            "{source:?}"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_preview_charges_unsupported_number_tokens_at_the_configuration_byte_limit()
-> Result<(), Box<dyn Error>> {
    const CONFIGURATION_BYTE_LIMIT: usize = 16 * 1024;
    const PROPERTY: &str = "number";

    let token_bytes = CONFIGURATION_BYTE_LIMIT
        .checked_sub(PROPERTY.len())
        .ok_or("configuration byte limit")?;
    let mut unsupported_token = String::with_capacity(token_bytes);
    unsupported_token.extend(std::iter::repeat_n('1', token_bytes));
    let known_number = DeclaredValue::Number(Number::from(1));

    for source in Source::CONFIGURED {
        let valid = source.document(source.resource_type(), r#"{"number":1}"#);
        let accepted = source.preview(valid.as_bytes())?;
        assert_eq!(
            source.configuration(&accepted)?.property(PROPERTY),
            Ok(DeclaredPropertyValue::Known(&known_number)),
            "{source:?}: valid configured number before boundary checks"
        );

        let exact_properties = format!(r#"{{"number":{unsupported_token}}}"#);
        let exact = source.document(source.resource_type(), &exact_properties);
        let exact_preview = source.preview(exact.as_bytes())?;
        assert_eq!(
            source.configuration(&exact_preview)?.property(PROPERTY),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: unsupported numeric token fits exactly in the configuration budget"
        );

        unsupported_token.push('1');
        let over_properties = format!(r#"{{"number":{unsupported_token}}}"#);
        let over = source.document(source.resource_type(), &over_properties);
        assert_eq!(
            source.preview(over.as_bytes()),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )),
            "{source:?}: one additional unsupported-number byte exceeds the budget"
        );
        unsupported_token.pop();

        let recovered = source.preview(valid.as_bytes())?;
        assert_eq!(
            recovered, accepted,
            "{source:?}: valid result recovers after rejection"
        );
        assert_eq!(
            source.configuration(&recovered)?.property(PROPERTY),
            Ok(DeclaredPropertyValue::Known(&known_number)),
            "{source:?}: rejected preview leaves no stale unknown value"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_preview_charges_supported_number_source_lexemes_at_the_configuration_byte_limit()
-> Result<(), Box<dyn Error>> {
    const CONFIGURATION_BYTE_LIMIT: usize = 16 * 1024;
    const NUMBER_PROPERTY: &str = "number";
    const FIXED_PROPERTY_BYTES: usize = NUMBER_PROPERTY.len()
        + "sibling".len()
        + "nullable".len()
        + "unsupported".len()
        + "1e400".len();

    let exact_token_bytes = CONFIGURATION_BYTE_LIMIT
        .checked_sub(FIXED_PROPERTY_BYTES)
        .ok_or("configuration byte limit")?;
    let exponent_zeros = exact_token_bytes
        .checked_sub(2)
        .ok_or("numeric token prefix")?;
    let mut exact_token = String::with_capacity(exact_token_bytes);
    exact_token.push_str("0e");
    exact_token.extend(std::iter::repeat_n('0', exponent_zeros));

    let zero = DeclaredValue::Number(Number::from_f64(0.0).ok_or("finite zero")?);
    let valid_properties = r#"{"number":0.0,"sibling":true,"nullable":null,"unsupported":1e400}"#;

    for source in Source::CONFIGURED {
        let valid = source.document(source.resource_type(), valid_properties);
        let accepted = source.preview(valid.as_bytes())?;
        let configuration = source.configuration(&accepted)?;
        assert_eq!(
            configuration.property(NUMBER_PROPERTY),
            Ok(DeclaredPropertyValue::Known(&zero)),
            "{source:?}: compact configured zero"
        );
        assert_eq!(
            configuration.property("sibling"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: known sibling remains available"
        );
        assert_eq!(
            configuration.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull),
            "{source:?}: explicit-null sibling remains distinct"
        );
        assert_eq!(
            configuration.property("omitted"),
            Ok(DeclaredPropertyValue::Absent),
            "{source:?}: omitted property remains distinct"
        );
        assert_eq!(
            configuration.property("unsupported"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: unsupported sibling does not erase known values"
        );

        for token in ["0.0", "0e0", "0e000"] {
            let properties = format!(
                r#"{{"number":{token},"sibling":true,"nullable":null,"unsupported":1e400}}"#
            );
            let document = source.document(source.resource_type(), &properties);
            assert_eq!(
                source.preview(document.as_bytes()),
                Ok(accepted.clone()),
                "{source:?}: equivalent compact numeric spelling {token}"
            );
        }

        let exact_properties = format!(
            r#"{{"number":{exact_token},"sibling":true,"nullable":null,"unsupported":1e400}}"#
        );
        let exact = source.document(source.resource_type(), &exact_properties);
        let exact_previews = source.preview(exact.as_bytes())?;
        let exact_configuration = source.configuration(&exact_previews)?;
        assert_eq!(
            exact_configuration.property(NUMBER_PROPERTY),
            Ok(DeclaredPropertyValue::Known(&zero)),
            "{source:?}: original numeric lexeme exactly fits the configuration budget"
        );
        assert_eq!(
            exact_configuration.property("sibling"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: exact-boundary number preserves its known sibling"
        );
        assert_eq!(
            exact_configuration.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull),
            "{source:?}: exact-boundary number preserves explicit null"
        );
        assert_eq!(
            exact_configuration.property("unsupported"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{source:?}: exact-boundary number preserves the distinct unsupported sibling"
        );

        exact_token.push('0');
        let spill_properties = format!(
            r#"{{"number":{exact_token},"sibling":true,"nullable":null,"unsupported":1e400}}"#
        );
        let spill = source.document(source.resource_type(), &spill_properties);
        assert_eq!(
            source.preview(spill.as_bytes()),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )),
            "{source:?}: one additional supported-number source byte exceeds the budget"
        );
        exact_token.pop();

        let recovered = source.preview(valid.as_bytes())?;
        assert_eq!(
            recovered, accepted,
            "{source:?}: valid values recover after spill rejection"
        );
        assert_eq!(
            source.configuration(&recovered)?.property("sibling"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            "{source:?}: recovery does not retain spill state"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_preview_preserves_unknown_reason_inside_sensitive_encodings()
-> Result<(), Box<dyn Error>> {
    for source in [Source::Terraform, Source::OpenTofu, Source::Pulumi] {
        for (token, expected) in [
            (
                "0.125",
                DeclaredPropertyValue::Known(&DeclaredValue::Sensitive),
            ),
            (
                "1e400",
                DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression),
            ),
        ] {
            let document = if matches!(source, Source::Pulumi) {
                let properties = format!(
                    r#"{{"enabled":true,"secret":{{"4dabf18193072939515e22adb298388d":"1b47061264138c4ac30d75fd1eb44270","plaintext":"{token}"}}}}"#,
                );
                source.document(source.resource_type(), &properties)
            } else {
                let attributes = format!(r#"{{"enabled":true,"secret":{token}}}"#);
                state_document(
                    source.resource_type(),
                    &attributes,
                    r#","sensitive_attributes":[[{"type":"get_attr","value":"secret"}]]"#,
                )
            };
            let previews = source.preview(document.as_bytes())?;
            let configuration = source.configuration(&previews)?;
            assert_enabled(source, configuration);
            assert_eq!(
                configuration.property("secret"),
                if matches!(source, Source::Terraform | Source::OpenTofu) {
                    Ok(DeclaredPropertyValue::Unknown(
                        &UnknownReason::UnsupportedExpression,
                    ))
                } else {
                    Ok(expected)
                },
                "{source:?}: {token}"
            );
        }
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_excludes_deposed_only_instances() -> Result<(), Box<dyn Error>> {
    let instance = r#"{"index_key":0,"deposed":"deadbeef","schema_version":0,"id":"old-bucket","attributes":{"enabled":false}}"#;
    for source in [Source::Terraform, Source::OpenTofu] {
        let document = state_document_with_instances(source.resource_type(), instance);
        let previews = source.preview(document.as_bytes())?;
        assert!(
            previews.is_empty(),
            "{source:?}: deposed instance is not live"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_keeps_live_declaration_in_either_instance_order()
-> Result<(), Box<dyn Error>> {
    let deposed = r#"{"index_key":0,"deposed":"deadbeef","schema_version":0,"id":"old-bucket","attributes":{"enabled":false,"arn":"arn:aws:s3:::deposed-bucket"}}"#;
    let live = r#"{"index_key":1,"schema_version":0,"id":"live-bucket","attributes":{"enabled":true,"arn":"arn:aws:s3:::live-bucket"}}"#;
    for source in [Source::Terraform, Source::OpenTofu] {
        for instances in [format!("{deposed},{live}"), format!("{live},{deposed}")] {
            let document = state_document_with_instances(source.resource_type(), &instances);
            let previews = source.preview(document.as_bytes())?;
            let [preview] = previews.as_ref() else {
                return Err(format!("{source:?}: expected one live preview").into());
            };
            assert_eq!(
                preview.declaration_id(),
                "aws_s3_bucket.bucket[1]",
                "{source:?}: live address is selected in either instance order"
            );
            let configuration = preview.configuration();
            for property in ["enabled", "arn"] {
                assert_eq!(
                    configuration.property(property),
                    Ok(DeclaredPropertyValue::Unknown(
                        &UnknownReason::UnsupportedExpression
                    )),
                    "{source:?}: live state does not establish configured {property}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_ignores_deposed_instance_before_live_replacement()
-> Result<(), Box<dyn Error>> {
    let instances = r#"{"index_key":0,"deposed":"deadbeef","schema_version":0,"id":"old-bucket","attributes":{"enabled":false,"arn":"arn:aws:s3:::deposed-bucket","deposed_only":"stale-deposed-property"}},{"index_key":0,"id":"live-bucket","attributes":{"enabled":true,"arn":"arn:aws:s3:::live-bucket","live_only":"current-live-property"}}"#;
    for source in [Source::Terraform, Source::OpenTofu] {
        let document = state_document_with_instances(source.resource_type(), instances);
        let previews = source.preview(document.as_bytes())?;
        let [preview] = previews.as_ref() else {
            return Err(format!("{source:?}: expected one live replacement preview").into());
        };
        assert_eq!(
            preview.declaration_id(),
            "aws_s3_bucket.bucket[0]",
            "{source:?}: live replacement retains its Terraform address"
        );
        let configuration = preview.configuration();
        for property in ["enabled", "arn", "deposed_only", "live_only"] {
            assert_eq!(
                configuration.property(property),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: state does not establish configured {property}"
            );
        }
        let rendered = format!("{previews:?}");
        assert!(!rendered.contains("stale-deposed-property"));
        assert!(!rendered.contains("arn:aws:s3:::deposed-bucket"));
        assert!(!rendered.contains("old-bucket"));
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_rejects_invalid_deposed_type() {
    let instance = r#"{"index_key":0,"deposed":42,"schema_version":0,"id":"bucket-1","attributes":{"enabled":true}}"#;
    for source in [Source::Terraform, Source::OpenTofu] {
        let document = state_document_with_instances(source.resource_type(), instance);
        let expected = match source {
            Source::Terraform => {
                DeclaredConfigPreviewError::Terraform(TfStateError::MalformedState)
            }
            Source::OpenTofu => DeclaredConfigPreviewError::OpenTofu(TfStateError::MalformedState),
            Source::CloudFormation | Source::Cdk | Source::Pulumi => continue,
        };
        assert_eq!(
            source.preview(document.as_bytes()),
            Err(expected),
            "{source:?}"
        );
    }
}

#[test]
fn iac_i13_terraform_preview_rejects_repeated_live_address() {
    let instances = r#"{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{"enabled":true}},{"index_key":0,"schema_version":0,"id":"bucket-2","attributes":{"enabled":false}}"#;
    for source in [Source::Terraform, Source::OpenTofu] {
        let document = state_document_with_instances(source.resource_type(), instances);
        let expected = match source {
            Source::Terraform => {
                DeclaredConfigPreviewError::Terraform(TfStateError::InvalidIdentity)
            }
            Source::OpenTofu => DeclaredConfigPreviewError::OpenTofu(TfStateError::InvalidIdentity),
            Source::CloudFormation | Source::Cdk | Source::Pulumi => continue,
        };
        assert_eq!(
            source.preview(document.as_bytes()),
            Err(expected),
            "{source:?}"
        );
    }
}

#[test]
fn iac_i13_pulumi_preview_keeps_input_order_and_skips_deleted_inputs() -> Result<(), Box<dyn Error>>
{
    let document = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::Group::alpha","type":"Group","custom":false,"id":"old","delete":true,"inputs":{"value":1e400}},{"urn":"urn:pulumi:dev::project::Group::zulu","type":"Group","custom":false,"inputs":{"value":true}},{"urn":"urn:pulumi:dev::project::Group::alpha","type":"Group","custom":false,"id":"new","inputs":{"value":null}}]}}"#;
    let previews = Source::Pulumi.preview(document)?;
    let [survivor, replacement] = previews.as_ref() else {
        return Err("expected two live Pulumi previews".into());
    };
    assert_eq!(
        survivor.declaration_id(),
        "urn:pulumi:dev::project::Group::zulu"
    );
    assert_eq!(
        survivor.configuration().property("value"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    assert_eq!(
        replacement.declaration_id(),
        "urn:pulumi:dev::project::Group::alpha"
    );
    assert_eq!(
        replacement.configuration().property("value"),
        Ok(DeclaredPropertyValue::ExplicitNull)
    );
    Ok(())
}
