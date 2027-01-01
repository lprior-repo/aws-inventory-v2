use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_resources::TemplateError;
use inventory_assessment::iac::declared_config::{
    ConfiguredValue, DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
    DeclaredConfigPreviewInput, DeclaredConfigSource, DeclaredPropertyValue, DeclaredValue,
    UnknownReason, preview_declared_configurations,
};
use inventory_assessment::iac::pulumi_export::PulumiError;
use inventory_assessment::iac::terraform_state::TfStateError;
use serde_json::json;
use std::error::Error;

#[path = "preview/source_boundaries.rs"]
mod source_boundaries;
#[path = "preview/state_values.rs"]
mod state_values;

const CDK_MANIFEST: &[u8] = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
const CLOUD_FORMATION: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"enabled":true,"nullable":null,"count":7,"tags":["one",2,true,null]}}}}"#;
const CDK_TEMPLATE: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"enabled":true,"nullable":null,"count":7,"tags":["one",2,true,null]}}}}"#;
const PULUMI_URN: &str = "urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket";
const SECRET_SENTINEL: &str = "aii13-preview-sensitive-sentinel";
const TERRAFORM_SENSITIVE_STATE: &[u8] = br#"{
    "version": 4,
    "terraform_version": "1.9.0",
    "serial": 7,
    "lineage": "L",
    "outputs": {
        "db_password": {"value": "super-secret-output", "type": "string", "sensitive": true}
    },
    "resources": [{
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "b",
        "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
        "instances": [{
            "index_key": 0,
            "schema_version": 0,
            "attributes": {
                "id": "b-1",
                "bucket": "b",
                "secret_access_key": "super-secret-attribute"
            },
            "sensitive_attributes": [[{"type": "get_attr", "value": "secret_access_key"}]]
        }],
        "sensitive_values": {"secret_access_key": "super-secret-attribute"}
    }]
}"#;

fn terraform_state(
    attributes: serde_json::Value,
    sensitive_attributes: serde_json::Value,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": [{
                "index_key": 0,
                "schema_version": 0,
                "id": "bucket-1",
                "attributes": attributes,
                "sensitive_attributes": sensitive_attributes,
            }],
        }],
    }))
}

fn terraform_state_with_ordered_values(
    first_key: &str,
    first_length: usize,
    second_key: &str,
    second_length: usize,
) -> Vec<u8> {
    format!(
        r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{{"{first_key}":"{}","{second_key}":"{}"}}}}]}}]}}"#,
        "x".repeat(first_length),
        "x".repeat(second_length),
    )
    .into_bytes()
}

fn terraform_many_instances(count: usize) -> Result<Vec<u8>, serde_json::Error> {
    let instances = (0..count)
        .map(|index| {
            json!({
                "index_key": index,
                "schema_version": 0,
                "id": format!("bucket-{index}"),
                "attributes": {"enabled": true, "payload": index},
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_vec(&json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": instances,
        }],
    }))
}

fn pulumi_export(inputs: serde_json::Value) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&json!({
        "version": 3,
        "deployment": {
            "resources": [{
                "urn": PULUMI_URN,
                "type": "aws:s3/bucket:Bucket",
                "inputs": inputs,
            }],
        },
    }))
}

fn assert_scalar_configuration(preview: &DeclaredConfigPreview, id: &str) {
    assert_eq!(preview.declaration_id(), id);
    assert_common_values(preview);
}

fn assert_common_values(preview: &DeclaredConfigPreview) {
    let configuration = preview.configuration();
    assert!(matches!(
        configuration.property("enabled"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Boolean(true)))
    ));
    assert!(matches!(
        configuration.property("nullable"),
        Ok(DeclaredPropertyValue::ExplicitNull)
    ));
    assert!(matches!(
        configuration.property("count"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Number(number)))
            if number == &serde_json::Number::from(7)
    ));
    assert!(matches!(
        configuration.property("omitted"),
        Ok(DeclaredPropertyValue::Absent)
    ));
    let tags = DeclaredValue::Array(
        vec![
            ConfiguredValue::Known(DeclaredValue::String(String::from("one"))),
            ConfiguredValue::Known(DeclaredValue::Number(serde_json::Number::from(2))),
            ConfiguredValue::Known(DeclaredValue::Boolean(true)),
            ConfiguredValue::ExplicitNull,
        ]
        .into_boxed_slice(),
    );
    assert_eq!(
        configuration.property("tags"),
        Ok(DeclaredPropertyValue::Known(&tags))
    );
}

fn one_preview(
    result: Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    id: &str,
) -> Result<DeclaredConfigPreview, Box<dyn Error>> {
    let previews = result?;
    if previews.len() != 1 {
        return Err("expected exactly one source preview".into());
    }
    let Some(preview) = previews.first() else {
        return Err("expected a source preview".into());
    };
    assert_scalar_configuration(preview, id);
    Ok(preview.clone())
}

fn terraform_preview(
    source: fn(&[u8]) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    bytes: &[u8],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    source(bytes)
}

#[test]
fn iac_i13_byte_previews_preserve_typed_values_null_and_omission_for_all_sources()
-> Result<(), Box<dyn Error>> {
    let cloudformation = one_preview(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            CLOUD_FORMATION,
        )),
        "Bucket",
    )?;
    let files = [ArtifactFile {
        path: "template.json",
        bytes: CDK_TEMPLATE,
    }];
    let cdk = one_preview(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: CDK_MANIFEST,
            files: &files,
        }),
        "Stack/Bucket",
    )?;
    let attributes = json!({
        "id": "bucket-1",
        "enabled": true,
        "nullable": null,
        "count": 7,
        "tags": ["one", 2, true, null],
    });
    let terraform_bytes = terraform_state(attributes, json!([]))?;
    let terraform =
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&terraform_bytes))?;
    let opentofu =
        preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(&terraform_bytes))?;
    let [terraform_preview] = terraform.as_ref() else {
        return Err("expected one Terraform state preview".into());
    };
    assert_eq!(
        terraform_preview.declaration_id(),
        "aws_s3_bucket.bucket[0]"
    );
    assert_eq!(
        terraform_preview.configuration().resource_type(),
        "aws_s3_bucket"
    );
    for property in ["id", "enabled", "nullable", "count", "tags"] {
        assert_eq!(
            terraform_preview.configuration().property(property),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{property}"
        );
    }
    assert_eq!(
        terraform_preview.configuration().property("omitted"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    let [opentofu_preview] = opentofu.as_ref() else {
        return Err("expected one OpenTofu state preview".into());
    };
    assert_eq!(
        terraform_preview.configuration(),
        opentofu_preview.configuration()
    );
    assert_eq!(terraform_preview.source(), DeclaredConfigSource::Terraform);
    assert_eq!(opentofu_preview.source(), DeclaredConfigSource::OpenTofu);
    let pulumi_bytes = pulumi_export(json!({
        "enabled": true,
        "nullable": null,
        "count": 7,
        "tags": ["one", 2, true, null],
    }))?;
    let pulumi = one_preview(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&pulumi_bytes)),
        PULUMI_URN,
    )?;

    assert_eq!(cloudformation.configuration(), cdk.configuration());
    assert_eq!(
        pulumi.configuration().resource_type(),
        "aws:s3/bucket:Bucket"
    );
    Ok(())
}

#[test]
fn iac_i13_cloudformation_and_cdk_duplicate_keys_reject_and_recover() -> Result<(), Box<dyn Error>>
{
    let duplicate = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"enabled":true,"enabled":false}}}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(duplicate)),
        Err(DeclaredConfigPreviewError::CloudFormation(
            TemplateError::MalformedJson
        ))
    );
    one_preview(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            CLOUD_FORMATION,
        )),
        "Bucket",
    )?;

    let duplicate_files = [ArtifactFile {
        path: "template.json",
        bytes: duplicate,
    }];
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: CDK_MANIFEST,
            files: &duplicate_files,
        }),
        Err(DeclaredConfigPreviewError::CdkTemplate(
            TemplateError::MalformedJson
        ))
    );
    let files = [ArtifactFile {
        path: "template.json",
        bytes: CDK_TEMPLATE,
    }];
    one_preview(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: CDK_MANIFEST,
            files: &files,
        }),
        "Stack/Bucket",
    )?;
    Ok(())
}

#[test]
fn iac_i13_terraform_and_opentofu_duplicate_keys_reject_and_recover() -> Result<(), Box<dyn Error>>
{
    let duplicate = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{"enabled":true,"enabled":false}}]}]}"#;
    for result in [
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(duplicate)),
        preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(duplicate)),
    ] {
        assert_eq!(result, Err(DeclaredConfigPreviewError::MalformedSource));
    }
    let valid = terraform_state(json!({ "enabled": true }), json!([]))?;
    for (result, id) in [
        (
            terraform_preview(
                |bytes| {
                    preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(bytes))
                },
                &valid,
            ),
            "aws_s3_bucket.bucket[0]",
        ),
        (
            terraform_preview(
                |bytes| {
                    preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(bytes))
                },
                &valid,
            ),
            "aws_s3_bucket.bucket[0]",
        ),
    ] {
        let previews = result?;
        if previews.len() != 1 {
            return Err("expected one recovered state preview".into());
        }
        let Some(preview) = previews.first() else {
            return Err("missing recovered state preview".into());
        };
        assert_eq!(preview.declaration_id(), id);
        assert!(matches!(
            preview.configuration().property("enabled"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        ));
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_duplicate_keys_reject_and_recover() -> Result<(), Box<dyn Error>> {
    let duplicate = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","inputs":{"enabled":true,"enabled":false}}]}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(duplicate)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::DuplicateField
        ))
    );
    let valid = pulumi_export(json!({ "enabled": true }))?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid))?;
    if previews.len() != 1 {
        return Err("expected one recovered Pulumi preview".into());
    }
    let Some(preview) = previews.first() else {
        return Err("missing recovered Pulumi preview".into());
    };
    assert_eq!(preview.declaration_id(), PULUMI_URN);
    assert!(matches!(
        preview.configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Boolean(true)))
    ));
    Ok(())
}

#[test]
fn iac_i13_unsupported_source_values_are_unknown_and_success_recovers() -> Result<(), Box<dyn Error>>
{
    let valid = preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
        CLOUD_FORMATION,
    ))?;
    let unresolved = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"enabled":{"Fn::Join":["",["a","b"]]}}}}}"#;
    let unknown =
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(unresolved))?;
    let Some(preview) = unknown.first() else {
        return Err("missing CloudFormation unknown preview".into());
    };
    assert!(matches!(
        preview.configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    ));
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            CLOUD_FORMATION,
        )),
        Ok(valid)
    );

    let valid_pulumi = pulumi_export(json!({ "enabled": true }))?;
    let first = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_pulumi))?;
    let unknown_pulumi = pulumi_export(json!({
        "enabled": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "known": false,
        },
    }))?;
    let next_unknown =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&unknown_pulumi))?;
    let Some(present_preview) = next_unknown.first() else {
        return Err("missing Pulumi unknown preview".into());
    };
    assert!(matches!(
        present_preview.configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    ));
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_pulumi)),
        Ok(first)
    );
    Ok(())
}

#[test]
fn iac_i13_pulumi_signed_outputs_preserve_value_presence_and_secrecy() -> Result<(), Box<dyn Error>>
{
    let pulumi = pulumi_export(json!({
        "known_without_flag": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": true,
        },
        "nullable": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": null,
        },
        "missing_value": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
        },
        "unknown": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "known": false,
        },
        "secret": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": SECRET_SENTINEL,
            "secret": true,
        },
        "public": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": "visible",
            "secret": false,
        },
    }))?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&pulumi))?;
    let Some(preview) = previews.first() else {
        return Err("expected a Pulumi declaration".into());
    };
    assert_eq!(previews.len(), 1);
    let configuration = preview.configuration();
    assert_eq!(
        configuration.property("known_without_flag"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    assert_eq!(
        configuration.property("nullable"),
        Ok(DeclaredPropertyValue::ExplicitNull)
    );
    assert_eq!(
        configuration.property("missing_value"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    assert_eq!(
        configuration.property("unknown"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    assert_eq!(
        configuration.property("secret"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );
    assert_eq!(
        configuration.property("public"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::String(
            String::from("visible")
        )))
    );
    assert_eq!(
        configuration.property("omitted"),
        Ok(DeclaredPropertyValue::Absent)
    );
    assert!(!format!("{previews:?}").contains(SECRET_SENTINEL));
    Ok(())
}

#[test]
fn iac_i13_pulumi_canonical_secret_envelopes_preserve_null_and_reject_opaque_or_conflicting_payloads()
-> Result<(), Box<dyn Error>> {
    const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
    const OUTPUT_SIGNATURE: &str = "d0e6a833031e9bbcd3f4e8bde6ca49a4";
    let nested_secret = json!({
        "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
        "plaintext": serde_json::to_string(SECRET_SENTINEL)?,
    });
    let repeated_secret = json!({
        "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
        "plaintext": serde_json::to_string(&nested_secret)?,
    });
    let valid = pulumi_export(json!({
        "sensitive_null": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "plaintext": "null",
        },
        "sensitive_text": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "plaintext": serde_json::to_string(SECRET_SENTINEL)?,
        },
        "nested_secret": repeated_secret,
    }))?;
    let inspect = |bytes: &[u8]| -> Result<DeclaredConfigPreview, Box<dyn Error>> {
        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes))?;
        let [preview]: [DeclaredConfigPreview; 1] = previews
            .into_vec()
            .try_into()
            .map_err(|_| "expected exactly one Pulumi secret preview")?;
        Ok(preview)
    };
    let accepted = inspect(&valid)?;
    let configuration = accepted.configuration();
    assert_eq!(
        configuration.property("sensitive_null"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::SensitiveNull))
    );
    assert_eq!(
        configuration.property("sensitive_text"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );
    assert_eq!(
        configuration.property("nested_secret"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );
    assert_eq!(
        configuration.property("omitted"),
        Ok(DeclaredPropertyValue::Absent)
    );
    assert!(!format!("{accepted:?}").contains(SECRET_SENTINEL));

    let unresolved = pulumi_export(json!({
        "ciphertext": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "ciphertext": SECRET_SENTINEL,
        },
        "ciphertext_with_null_value": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "ciphertext": SECRET_SENTINEL,
            "value": null,
        },
        "wrong_value_field": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "value": null,
        },
        "conflicting_payloads": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "plaintext": "null",
            "ciphertext": SECRET_SENTINEL,
        },
        "plaintext_with_null_value": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "plaintext": "null",
            "value": null,
        },
        "malformed_plaintext": {
            "4dabf18193072939515e22adb298388d": SECRET_SIGNATURE,
            "plaintext": "not-json",
        },
        "wrong_signature_field": {
            "4dabf18193072939515e22adb298388d": OUTPUT_SIGNATURE,
            "plaintext": "null",
        },
    }))?;
    let rejected = inspect(&unresolved)?;
    for property in [
        "ciphertext",
        "ciphertext_with_null_value",
        "wrong_value_field",
        "conflicting_payloads",
        "plaintext_with_null_value",
        "malformed_plaintext",
        "wrong_signature_field",
    ] {
        assert_eq!(
            rejected.configuration().property(property),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            )),
            "{property}"
        );
    }
    assert!(!format!("{rejected:?}").contains(SECRET_SENTINEL));

    let repeated_field = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","inputs":{"secret":{"4dabf18193072939515e22adb298388d":"1b47061264138c4ac30d75fd1eb44270","plaintext":"null","plaintext":"\"duplicate\""}}}]}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(repeated_field)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::DuplicateField
        ))
    );
    assert_eq!(inspect(&valid)?, accepted);
    Ok(())
}

#[test]
fn iac_i13_pulumi_signed_output_dependencies_reject_non_strings_and_recover()
-> Result<(), Box<dyn Error>> {
    let valid = pulumi_export(json!({
        "value": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": true,
            "dependencies": [PULUMI_URN],
        },
        "nullable": {
            "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
            "value": null,
            "dependencies": [],
        },
        "secret": {
            "4dabf18193072939515e22adb298388d": "1b47061264138c4ac30d75fd1eb44270",
            "plaintext": serde_json::to_string(SECRET_SENTINEL)?,
        },
    }))?;
    let signed_preview = |bytes: &[u8]| -> Result<DeclaredConfigPreview, Box<dyn Error>> {
        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes))?;
        let [preview]: [DeclaredConfigPreview; 1] = previews
            .into_vec()
            .try_into()
            .map_err(|_| "expected exactly one signed-output preview")?;
        assert_eq!(preview.declaration_id(), PULUMI_URN);
        Ok(preview)
    };
    let assert_valid = |bytes: &[u8]| -> Result<(), Box<dyn Error>> {
        let preview = signed_preview(bytes)?;
        let configuration = preview.configuration();
        assert_eq!(
            configuration.property("value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
        );
        assert_eq!(
            configuration.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull)
        );
        assert_eq!(
            configuration.property("secret"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
        );
        assert_eq!(
            configuration.property("omitted"),
            Ok(DeclaredPropertyValue::Absent)
        );
        assert!(!format!("{preview:?}").contains(SECRET_SENTINEL));
        Ok(())
    };

    assert_valid(&valid)?;
    for dependencies in [json!(false), json!([false]), json!([PULUMI_URN, 1])] {
        let malformed = pulumi_export(json!({
            "value": {
                "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
                "value": true,
                "dependencies": dependencies.clone(),
            },
            "secret": {
                "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
                "value": SECRET_SENTINEL,
                "secret": true,
                "dependencies": dependencies.clone(),
            },
            "wrapped": {
                "4dabf18193072939515e22adb298388d": "1b47061264138c4ac30d75fd1eb44270",
                "plaintext": serde_json::to_string(SECRET_SENTINEL)?,
                "dependencies": dependencies,
            },
        }))?;
        let rejected = signed_preview(&malformed)?;
        assert!(!format!("{rejected:?}").contains(SECRET_SENTINEL));
        assert_eq!(
            rejected.configuration().property("value"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        );
        assert_eq!(
            rejected.configuration().property("secret"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        );
        assert_eq!(
            rejected.configuration().property("wrapped"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        );
        let recovered = signed_preview(&pulumi_export(json!({
            "value": {
                "4dabf18193072939515e22adb298388d": "d0e6a833031e9bbcd3f4e8bde6ca49a4",
                "value": false,
                "dependencies": [],
            }
        }))?)?;
        assert_eq!(
            recovered.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false)))
        );
        assert_valid(&valid)?;
    }
    Ok(())
}

#[test]
fn iac_i13_previews_redact_terraform_and_pulumi_sensitive_values() -> Result<(), Box<dyn Error>> {
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(
        TERRAFORM_SENSITIVE_STATE,
    ))?;
    let [preview] = previews.as_ref() else {
        return Err("expected one Terraform declaration".into());
    };
    assert_eq!(preview.declaration_id(), "aws_s3_bucket.b[0]");
    assert_eq!(
        preview.configuration().property("secret_access_key"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    let rendered = format!("{previews:?}");
    assert!(!rendered.contains("super-secret-attribute"));
    assert!(!rendered.contains("super-secret-output"));

    let pulumi = pulumi_export(json!({
        "secret": {
            "4dabf18193072939515e22adb298388d": "1b47061264138c4ac30d75fd1eb44270",
            "plaintext": serde_json::to_string(SECRET_SENTINEL)?,
        },
    }))?;
    let resolved_previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&pulumi))?;
    let Some(present_preview) = resolved_previews.first() else {
        return Err("expected a Pulumi declaration".into());
    };
    assert_eq!(
        present_preview.configuration().property("secret"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
    );
    assert!(!format!("{resolved_previews:?}").contains(SECRET_SENTINEL));
    Ok(())
}

#[test]
fn iac_i13_preview_value_byte_budget_has_exact_and_over_limit_outcomes()
-> Result<(), Box<dyn Error>> {
    let at_limit = terraform_state(json!({ "value": "x".repeat(16_379) }), json!([]))?;
    let exact = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&at_limit))?;
    let Some(preview) = exact.first() else {
        return Err("missing exact-budget preview".into());
    };
    assert_eq!(
        preview.configuration().property("value"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );

    let one_over = terraform_state(json!({ "value": "x".repeat(16_380) }), json!([]))?;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&one_over)),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded,
        ))
    );
    Ok(())
}

#[test]
fn iac_i13_aggregate_preview_budget_rejects_whole_configuration_independent_of_key_order() {
    let first = terraform_state_with_ordered_values("alpha", 9_000, "omega", 9_001);
    let reversed = terraform_state_with_ordered_values("omega", 9_000, "alpha", 9_001);
    let expected = Err(DeclaredConfigPreviewError::Configuration(
        DeclaredConfigError::ConfigurationLimitExceeded,
    ));
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&first)),
        expected
    );
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&reversed)),
        expected
    );
}

#[test]
fn iac_i13_terraform_preview_preserves_bounded_instance_fanout() -> Result<(), Box<dyn Error>> {
    let input = terraform_many_instances(256)?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&input))?;
    assert_eq!(previews.len(), 256);
    for (index, preview) in previews.iter().enumerate() {
        assert_eq!(
            preview.declaration_id(),
            format!("aws_s3_bucket.bucket[{index}]")
        );
        assert_eq!(
            preview.configuration().property("payload"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::UnsupportedExpression
            ))
        );
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_rejects_oversized_fanout_before_projection()
-> Result<(), Box<dyn Error>> {
    let oversized = terraform_many_instances(1_024)?;
    for source in [
        DeclaredConfigPreviewInput::Terraform(&oversized),
        DeclaredConfigPreviewInput::OpenTofu(&oversized),
    ] {
        assert_eq!(
            preview_declared_configurations(source),
            Err(DeclaredConfigPreviewError::InputLimitExceeded)
        );
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_deleted_rows_are_omitted_without_shifting_live_rows() -> Result<(), Box<dyn Error>>
{
    let deleted_mixed = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::Group::replace","type":"Group","custom":false,"id":"old","delete":true,"inputs":{"value":"deleted"}},{"urn":"urn:pulumi:dev::project::Group::survivor","type":"Group","custom":false,"inputs":{"value":"survivor"}},{"urn":"urn:pulumi:dev::project::Group::replace","type":"Group","custom":false,"id":"new","inputs":{"value":"replacement"}}]}}"#;
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(deleted_mixed))?;
    assert_eq!(previews.len(), 2);
    for (preview, (expected_id, expected_value)) in previews.iter().zip([
        ("urn:pulumi:dev::project::Group::survivor", "survivor"),
        ("urn:pulumi:dev::project::Group::replace", "replacement"),
    ]) {
        assert_eq!(preview.declaration_id(), expected_id);
        assert!(matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == expected_value
        ));
    }
    Ok(())
}

#[test]
fn iac_i13_pulumi_empty_and_incomplete_exports_recover_without_stale_previews()
-> Result<(), Box<dyn Error>> {
    let valid = pulumi_export(json!({ "enabled": true }))?;
    let accepted = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid))?;
    let incomplete = br#"{"version":3,"deployment":{"pending_operations":[{}],"resources":[]}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(incomplete)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::IncompleteExport
        ))
    );
    let empty = br#"{"version":3,"deployment":{"resources":[]}}"#;
    assert!(preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(empty))?.is_empty());
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid)),
        Ok(accepted)
    );
    Ok(())
}

#[test]
fn iac_i13_preview_accepts_pulumi_local_resource_types() -> Result<(), Box<dyn Error>> {
    let pulumi = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1local_component::resource","type":"1local_component","custom":false,"inputs":{"enabled":true}}]}}"#;
    let custom_pulumi = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Custom::Foo.Bar::resource","type":"Custom::Foo.Bar","custom":false,"inputs":{"enabled":true}}]}}"#;
    let custom_previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(custom_pulumi))?;
    let Some(custom_preview) = custom_previews.first() else {
        return Err("missing Pulumi custom-type preview".into());
    };
    assert_eq!(custom_previews.len(), 1);
    assert_eq!(
        custom_preview.configuration().resource_type(),
        "Custom::Foo.Bar"
    );
    let invalid_cloudformation = br#"{"Resources":{"Example":{"Type":"Custom::Foo.Bar"}}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            invalid_cloudformation,
        )),
        Err(DeclaredConfigPreviewError::CloudFormation(
            TemplateError::InvalidResourceType
        ))
    );
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(pulumi))?;
    let Some(preview) = previews.first() else {
        return Err("missing Pulumi local-component preview".into());
    };
    assert_eq!(previews.len(), 1);
    assert_eq!(preview.configuration().resource_type(), "1local_component");
    assert!(matches!(
        preview.configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Boolean(true)))
    ));
    let cloudformation =
        br#"{"Resources":{"Example":{"Type":"1local_component","Properties":{"enabled":true}}}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(cloudformation)),
        Err(DeclaredConfigPreviewError::CloudFormation(
            TemplateError::InvalidResourceType
        ))
    );
    Ok(())
}

#[test]
fn iac_i13_previews_apply_source_specific_resource_type_grammars() -> Result<(), Box<dyn Error>> {
    let cfn_duplicate_path = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","Properties":{"Settings.Value":true,"Settings . Value":false}}}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            cfn_duplicate_path
        )),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::DuplicatePropertyPath,
        ))
    );
    let cdk_duplicate_path = [ArtifactFile {
        path: "template.json",
        bytes: cfn_duplicate_path,
    }];
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: CDK_MANIFEST,
            files: &cdk_duplicate_path,
        }),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::DuplicatePropertyPath,
        ))
    );
    let bare = br#"{"Resources":{"Bucket":{"Type":"Bucket"}}}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(bare)),
        Err(DeclaredConfigPreviewError::CloudFormation(
            TemplateError::InvalidResourceType
        ))
    );
    let files = [ArtifactFile {
        path: "template.json",
        bytes: bare,
    }];
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: CDK_MANIFEST,
            files: &files,
        }),
        Err(DeclaredConfigPreviewError::CdkTemplate(
            TemplateError::InvalidResourceType
        ))
    );

    let oversized_type = "a".repeat(257);
    let oversized_state = serde_json::to_vec(&json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": oversized_type,
            "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": [{"index_key": 0, "schema_version": 0, "id": "bucket-1", "attributes": {}}],
        }],
    }))?;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&oversized_state)),
        Err(DeclaredConfigPreviewError::Terraform(
            TfStateError::InvalidIdentity
        ))
    );

    let component = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::Group::group","type":"Group","custom":false}]}}"#;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(component))?;
    let Some(preview) = previews.first() else {
        return Err("missing Pulumi component declaration".into());
    };
    assert_eq!(previews.len(), 1);
    assert_eq!(preview.configuration().resource_type(), "Group");
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_sensitive_metadata_shape_is_validated() -> Result<(), Box<dyn Error>> {
    let invalid = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{"secret":"hidden"},"sensitive_attributes":["secret"]}]}]}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(invalid)),
        Err(DeclaredConfigPreviewError::Terraform(
            TfStateError::MalformedState
        ))
    );
    Ok(())
}

#[test]
fn iac_i13_terraform_missing_or_null_attributes_reject_and_recover() -> Result<(), Box<dyn Error>> {
    let valid = terraform_state(json!({ "enabled": true }), json!([]))?;
    let accepted = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&valid))?;
    let missing = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1"}]}]}"#;
    let null = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":null}]}]}"#;
    for input in [
        DeclaredConfigPreviewInput::Terraform(missing),
        DeclaredConfigPreviewInput::OpenTofu(missing),
    ] {
        assert_eq!(
            preview_declared_configurations(input),
            Err(DeclaredConfigPreviewError::MalformedSource)
        );
    }
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(null)),
        Err(DeclaredConfigPreviewError::Terraform(
            TfStateError::MalformedState
        ))
    );
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(null)),
        Err(DeclaredConfigPreviewError::OpenTofu(
            TfStateError::MalformedState
        ))
    );
    for (source, expected_source) in [
        (
            DeclaredConfigPreviewInput::Terraform(&valid),
            DeclaredConfigSource::Terraform,
        ),
        (
            DeclaredConfigPreviewInput::OpenTofu(&valid),
            DeclaredConfigSource::OpenTofu,
        ),
    ] {
        let previews = preview_declared_configurations(source)?;
        let [preview] = previews.as_ref() else {
            return Err("expected one recovered state preview".into());
        };
        let [accepted_preview] = accepted.as_ref() else {
            return Err("expected one accepted Terraform state preview".into());
        };
        assert_eq!(preview.configuration(), accepted_preview.configuration());
        assert_eq!(preview.source(), expected_source);
    }
    Ok(())
}

#[test]
fn iac_i13_invalid_preview_after_success_does_not_publish_partial_or_stale_data()
-> Result<(), Box<dyn Error>> {
    let accepted = terraform_state(json!({ "enabled": true }), json!([]))?;
    let first = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&accepted))?;
    let malformed = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{"enabled":true}},{"index_key":1,"schema_version":0,"id":"bucket-2","attributes":[]}]}]}"#;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(malformed)),
        Err(DeclaredConfigPreviewError::Terraform(
            TfStateError::MalformedState
        ))
    );
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&accepted)),
        Ok(first)
    );
    Ok(())
}

#[test]
fn iac_i13_terraform_preview_rejects_missing_sensitive_attribute_path() -> Result<(), Box<dyn Error>>
{
    let valid = terraform_state(
        json!({ "secret": SECRET_SENTINEL }),
        json!([[{"type": "get_attr", "value": "secret"}]]),
    )?;
    let accepted = preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&valid))?;
    let Some(preview) = accepted.first() else {
        return Err("expected a Terraform declaration".into());
    };
    assert_eq!(
        preview.configuration().property("secret"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    assert!(!format!("{accepted:?}").contains(SECRET_SENTINEL));

    let invalid = terraform_state(
        json!({ "secret": SECRET_SENTINEL }),
        json!([[{"type": "get_attr", "value": "absent"}]]),
    )?;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&invalid)),
        Err(DeclaredConfigPreviewError::MalformedSource)
    );
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&valid)),
        Ok(accepted)
    );
    Ok(())
}

#[test]
fn typed_sensitive_indices_resolve_against_the_selected_state_value() -> Result<(), Box<dyn Error>>
{
    for (key, valid) in [
        (json!({"type":"number","value":"0"}), true),
        (json!({"type":"number","value":0}), true),
        (json!({"type":"number","value":"1"}), false),
        (json!({"type":"number","value":"0.5"}), false),
    ] {
        let state = terraform_state(
            json!({"items":[{"name": SECRET_SENTINEL}]}),
            json!([[{"type":"get_attr","value":"items"}, {"type":"index","value":key},
                {"type":"index","value":{"type":"string","value":"name"}}]]),
        )?;
        for input in [
            DeclaredConfigPreviewInput::Terraform(&state),
            DeclaredConfigPreviewInput::OpenTofu(&state),
        ] {
            let result = preview_declared_configurations(input);
            if !valid {
                assert_eq!(result, Err(DeclaredConfigPreviewError::MalformedSource));
                continue;
            }
            let previews = result?;
            let [row] = previews.as_ref() else {
                return Err("expected one state declaration".into());
            };
            assert_eq!(
                row.configuration().property("items"),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                ))
            );
            assert!(!format!("{previews:?}").contains(SECRET_SENTINEL));
        }
    }
    Ok(())
}

#[test]
fn terraform_root_sensitive_state_keeps_identity_without_publishing_values()
-> Result<(), Box<dyn Error>> {
    let state = terraform_state(
        json!({"secret": SECRET_SENTINEL, "enabled": true}),
        json!([[]]),
    )?;
    for input in [
        DeclaredConfigPreviewInput::Terraform(&state),
        DeclaredConfigPreviewInput::OpenTofu(&state),
    ] {
        let previews = preview_declared_configurations(input)?;
        let [preview] = previews.as_ref() else {
            return Err("expected one root-sensitive declaration".into());
        };
        assert_eq!(preview.declaration_id(), "aws_s3_bucket.bucket[0]");
        for property in ["secret", "enabled"] {
            assert_eq!(
                preview.configuration().property(property),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                ))
            );
        }
        assert!(!format!("{previews:?}").contains(SECRET_SENTINEL));
    }
    Ok(())
}

#[test]
fn iac_i13_cloudformation_property_path_depth_accepts_64_and_rejects_65()
-> Result<(), Box<dyn Error>> {
    let accepted_path = vec!["field"; 64].join(".");
    let accepted_properties = serde_json::Map::from_iter([(accepted_path.clone(), json!(true))]);
    let accepted = serde_json::to_vec(&json!({
        "Resources": {
            "Bucket": {
                "Type": "AWS::S3::Bucket",
                "Properties": accepted_properties,
            }
        }
    }))?;
    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(&accepted))?;
    let Some(preview) = previews.first() else {
        return Err("expected a CloudFormation declaration".into());
    };
    assert_eq!(previews.len(), 1);
    assert!(matches!(
        preview.configuration().property(&accepted_path),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Boolean(true)))
    ));

    let rejected_path = vec!["field"; 65].join(".");
    let rejected_properties = serde_json::Map::from_iter([(rejected_path, json!(true))]);
    let rejected = serde_json::to_vec(&json!({
        "Resources": {
            "Bucket": {
                "Type": "AWS::S3::Bucket",
                "Properties": rejected_properties,
            }
        }
    }))?;
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(&rejected)),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::PropertyPathTooLong,
        ))
    );
    Ok(())
}
