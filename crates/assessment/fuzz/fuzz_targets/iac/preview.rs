use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreview, DeclaredConfigPreviewError, DeclaredConfigPreviewInput,
    DeclaredConfigSource, DeclaredPropertyValue, DeclaredValue, UnknownReason,
    normalize_declared_configuration_for_source, preview_declared_configurations,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const PULUMI_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket";
const SECRET_SENTINEL: &str = "fuzz-preview-secret-do-not-disclose";
const COMPUTED_SIGNATURE: &str = "d0e6a833031e9bbcd3f4e8bde6ca49a4";
const SECRET_SIGNATURE: &str = "1b47061264138c4ac30d75fd1eb44270";
const SIGNATURE_KEY: &str = "4dabf18193072939515e22adb298388d";
const UNKNOWN: DeclaredPropertyValue<'static> =
    DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression);
const EMPTY_PULUMI_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[]}}"#;
const VALID_PULUMI_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"inputs":{"name":"bucket"}}]}}"#;
const MALFORMED_PULUMI_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":["#;

#[derive(Clone, Copy)]
enum Source {
    CloudFormation,
    Cdk,
    Terraform,
    OpenTofu,
    Pulumi,
}

impl Source {
    fn config_source(self) -> Option<DeclaredConfigSource> {
        match self {
            Self::Terraform => Some(DeclaredConfigSource::Terraform),
            Self::OpenTofu => Some(DeclaredConfigSource::OpenTofu),
            Self::CloudFormation | Self::Cdk | Self::Pulumi => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::CloudFormation => "Bucket",
            Self::Cdk => "App/Bucket",
            Self::Terraform | Self::OpenTofu => "aws_s3_bucket.bucket",
            Self::Pulumi => PULUMI_URN,
        }
    }
}

const SOURCES: [Source; 5] = [
    Source::CloudFormation,
    Source::Cdk,
    Source::Terraform,
    Source::OpenTofu,
    Source::Pulumi,
];

#[derive(Clone, Copy, Debug)]
enum Mutation {
    Null,
    Omitted,
    Unsupported,
    Malformed,
    Truncated,
    DuplicateField,
    TrailingFragment,
    Sensitive,
}

pub(super) fn seed() {
    exercise(&[1, 4, 3]);
    let accepted =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(VALID_PULUMI_EXPORT))
            .expect("valid Pulumi configuration preview was rejected");
    let [preview] = accepted.as_ref() else {
        panic!("valid Pulumi preview did not return one declaration");
    };
    assert_eq!(preview.declaration_id(), PULUMI_URN);
    assert!(matches!(
        preview.configuration().property("name"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value))) if value == "bucket"
    ));
    let empty =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(EMPTY_PULUMI_EXPORT))
            .expect("empty Pulumi preview was rejected");
    assert!(empty.is_empty());
    assert!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(
            MALFORMED_PULUMI_EXPORT
        ))
        .is_err()
    );
    let recovered =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(VALID_PULUMI_EXPORT))
            .expect("Pulumi preview was not recoverable after malformed input");
    assert_eq!(recovered, accepted);
}

pub(super) fn exercise(data: &[u8]) {
    let name = payload_text(data);
    let enabled = data.first().is_some_and(|byte| byte & 1 == 1);
    let count = data.first().copied().unwrap_or_default() % 251;
    for source in SOURCES {
        assert_preview(
            preview(source, &name, enabled, count, None),
            source,
            &name,
            enabled,
            count,
        );
    }
    let source = SOURCES[usize::from(data.get(1).copied().unwrap_or_default()) % SOURCES.len()];
    let mutation = mutation(data.get(2).copied().unwrap_or_default());
    assert_mutation(
        preview(source, &name, enabled, count, Some(mutation)),
        source,
        mutation,
    );
    assert_preview(
        preview(source, &name, enabled, count, None),
        source,
        &name,
        enabled,
        count,
    );
    if let Some(source) = source.config_source() {
        assert_explicit_configuration(source, enabled, count);
    }
}

fn payload_text(data: &[u8]) -> String {
    let mut text = String::from("x");
    text.extend(
        data.iter()
            .take(32)
            .map(|byte| char::from(b' ' + byte % 95)),
    );
    text
}

fn mutation(selector: u8) -> Mutation {
    match selector % 8 {
        0 => Mutation::Null,
        1 => Mutation::Omitted,
        2 => Mutation::Unsupported,
        3 => Mutation::Malformed,
        4 => Mutation::Truncated,
        5 => Mutation::DuplicateField,
        6 => Mutation::TrailingFragment,
        _ => Mutation::Sensitive,
    }
}

fn properties(name: &str, enabled: bool, count: u8) -> Value {
    json!({
        "name": name,
        "enabled": enabled,
        "count": count,
        "tags": ["storage", {"replicas": count}],
        "nullable": null
    })
}

fn document(source: Source, name: &str, enabled: bool, count: u8) -> Value {
    let properties = properties(name, enabled, count);
    match source {
        Source::CloudFormation | Source::Cdk => json!({
            "Resources": {
                "Bucket": {
                    "Type": "AWS::S3::Bucket",
                    "Properties": properties
                }
            }
        }),
        Source::Terraform | Source::OpenTofu => json!({
            "version": 4,
            "serial": 1,
            "lineage": "fuzz-preview",
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "bucket",
                "provider": "hashicorp/aws",
                "instances": [{"id": "bucket-id", "attributes": properties}]
            }]
        }),
        Source::Pulumi => json!({
            "version": 3,
            "deployment": {
                "resources": [{
                    "urn": PULUMI_URN,
                    "type": "aws:s3/bucket:Bucket",
                    "custom": true,
                    "id": "bucket-id",
                    "inputs": properties
                }]
            }
        }),
    }
}

fn preview(
    source: Source,
    name: &str,
    enabled: bool,
    count: u8,
    mutation: Option<Mutation>,
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    let mut root = document(source, name, enabled, count);
    if let Some(mutation) = mutation {
        mutate(source, &mut root, mutation);
    }
    let mut bytes = encode(&root);
    match mutation {
        Some(Mutation::Truncated) => {
            bytes.truncate(bytes.len().saturating_sub(1));
        }
        Some(Mutation::DuplicateField) => inject_duplicate_field(&mut bytes, enabled),
        Some(Mutation::TrailingFragment) => bytes.extend_from_slice(b" null"),
        _ => {}
    }
    match source {
        Source::CloudFormation => {
            preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(&bytes))
        }
        Source::Cdk => {
            let manifest = br#"{"artifacts":{"App":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
            let files = [ArtifactFile {
                path: "template.json",
                bytes: &bytes,
            }];
            preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
                manifest,
                files: &files,
            })
        }
        Source::Terraform => {
            preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(&bytes))
        }
        Source::OpenTofu => {
            preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(&bytes))
        }
        Source::Pulumi => {
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
        }
    }
}

fn mutate(source: Source, root: &mut Value, mutation: Mutation) {
    match mutation {
        Mutation::Malformed => set_properties(source, root, Value::Array(Vec::new())),
        Mutation::Null => set_property(source, root, "name", Value::Null),
        Mutation::Omitted => {
            if let Some(properties) = properties_mut(source, root) {
                properties.remove("name");
            }
        }
        Mutation::Unsupported => {
            let unsupported = match source {
                Source::CloudFormation | Source::Cdk => json!({"Fn::Sub": "${Token}"}),
                Source::Terraform | Source::OpenTofu => {
                    let mut value = json!("nested");
                    for _ in 0..10 {
                        value = Value::Array(vec![value]);
                    }
                    value
                }
                Source::Pulumi => Value::Object(Map::from_iter([
                    (
                        SIGNATURE_KEY.to_owned(),
                        Value::String(COMPUTED_SIGNATURE.to_owned()),
                    ),
                    (String::from("known"), Value::Bool(false)),
                ])),
            };
            set_property(source, root, "name", unsupported);
        }
        Mutation::Sensitive => match source {
            Source::Terraform | Source::OpenTofu => {
                if let Some(instance) = root
                    .pointer_mut("/resources/0/instances/0")
                    .and_then(Value::as_object_mut)
                {
                    instance.insert(
                        "sensitive_attributes".to_owned(),
                        json!([[{"type":"get_attr","value":"name"}]]),
                    );
                }
                set_property(
                    source,
                    root,
                    "name",
                    Value::String(SECRET_SENTINEL.to_owned()),
                );
            }
            Source::Pulumi => set_property(
                source,
                root,
                "name",
                Value::Object(Map::from_iter([
                    (
                        SIGNATURE_KEY.to_owned(),
                        Value::String(SECRET_SIGNATURE.to_owned()),
                    ),
                    (
                        String::from("plaintext"),
                        Value::String(format!("\"{SECRET_SENTINEL}\"")),
                    ),
                ])),
            ),
            Source::CloudFormation | Source::Cdk => {
                set_property(source, root, "name", json!({"Fn::Sub": SECRET_SENTINEL}));
            }
        },
        Mutation::Truncated | Mutation::DuplicateField | Mutation::TrailingFragment => {}
    }
}

fn properties_mut(source: Source, root: &mut Value) -> Option<&mut Map<String, Value>> {
    match source {
        Source::CloudFormation | Source::Cdk => root
            .pointer_mut("/Resources/Bucket/Properties")?
            .as_object_mut(),
        Source::Terraform | Source::OpenTofu => root
            .pointer_mut("/resources/0/instances/0/attributes")?
            .as_object_mut(),
        Source::Pulumi => root
            .pointer_mut("/deployment/resources/0/inputs")?
            .as_object_mut(),
    }
}

fn set_property(source: Source, root: &mut Value, key: &str, value: Value) {
    if let Some(properties) = properties_mut(source, root) {
        properties.insert(key.to_owned(), value);
    }
}

fn set_properties(source: Source, root: &mut Value, value: Value) {
    match source {
        Source::CloudFormation | Source::Cdk => {
            root["Resources"]["Bucket"]["Properties"] = value;
        }
        Source::Terraform | Source::OpenTofu => {
            root["resources"][0]["instances"][0]["attributes"] = value;
        }
        Source::Pulumi => root["deployment"]["resources"][0]["inputs"] = value,
    }
}

fn inject_duplicate_field(bytes: &mut Vec<u8>, enabled: bool) {
    let field = if enabled {
        b"\"enabled\":true".as_slice()
    } else {
        b"\"enabled\":false".as_slice()
    };
    let Some(position) = bytes
        .windows(field.len())
        .position(|window| window == field)
    else {
        return;
    };
    let Some(end) = position.checked_add(field.len()) else {
        return;
    };
    let mut duplicate = Vec::with_capacity(field.len().saturating_mul(2).saturating_add(1));
    duplicate.extend_from_slice(field);
    duplicate.push(b',');
    duplicate.extend_from_slice(field);
    bytes.splice(position..end, duplicate);
}

fn encode(value: &Value) -> Vec<u8> {
    match serde_json::to_vec(value) {
        Ok(bytes) => bytes,
        Err(error) => panic!("could not encode bounded preview fixture: {error}"),
    }
}

fn assert_preview(
    result: Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    source: Source,
    name: &str,
    enabled: bool,
    count: u8,
) {
    let Ok(previews) = result else {
        panic!("valid declaration preview was rejected: {result:?}");
    };
    let [preview] = previews.as_ref() else {
        panic!("expected one declaration preview, got {}", previews.len());
    };
    assert_eq!(preview.declaration_id(), source.id());
    let configuration = preview.configuration();
    if source.config_source().is_some() {
        for property in ["name", "enabled", "count", "tags", "nullable"] {
            assert_eq!(configuration.property(property), Ok(UNKNOWN), "{property}");
        }
        assert_eq!(configuration.property("omitted"), Ok(UNKNOWN));
    } else {
        assert!(matches!(
            configuration.property("name"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value))) if value == name
        ));
        assert_eq!(
            configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(
                enabled
            )))
        );
        assert!(matches!(
            configuration.property("count"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::Number(value)))
                if value.as_u64() == Some(u64::from(count))
        ));
        assert_eq!(
            configuration.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull)
        );
        assert_eq!(
            configuration.property("omitted"),
            Ok(DeclaredPropertyValue::Absent)
        );
        assert!(matches!(
            configuration.property("tags"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::Array(values)))
                if matches!(values.as_ref(), [
                    inventory_assessment::iac::declared_config::ConfiguredValue::Known(DeclaredValue::String(label)),
                    inventory_assessment::iac::declared_config::ConfiguredValue::Known(DeclaredValue::Object(fields))
                ] if label == "storage"
                    && matches!(fields.get("replicas"), Some(inventory_assessment::iac::declared_config::ConfiguredValue::Known(DeclaredValue::Number(value))) if value.as_u64() == Some(u64::from(count))))
        ));
    }
}

fn assert_mutation(
    result: Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    source: Source,
    mutation: Mutation,
) {
    if matches!(
        mutation,
        Mutation::Malformed | Mutation::Truncated | Mutation::TrailingFragment
    ) {
        assert!(
            result.is_err(),
            "malformed preview input was accepted: {mutation:?}"
        );
        return;
    }
    if matches!(mutation, Mutation::DuplicateField) {
        assert_duplicate_rejected(result, source);
        return;
    }
    let Ok(previews) = result else {
        panic!("valid mutated preview was rejected: {result:?}");
    };
    let [preview] = previews.as_ref() else {
        panic!(
            "expected one mutated declaration preview, got {}",
            previews.len()
        );
    };
    match mutation {
        Mutation::Null => {
            let expected = if source.config_source().is_some() {
                UNKNOWN
            } else {
                DeclaredPropertyValue::ExplicitNull
            };
            assert_eq!(preview.configuration().property("name"), Ok(expected));
        }
        Mutation::Omitted => {
            let expected = if source.config_source().is_some() {
                UNKNOWN
            } else {
                DeclaredPropertyValue::Absent
            };
            assert_eq!(preview.configuration().property("name"), Ok(expected));
        }
        Mutation::Unsupported => assert_eq!(preview.configuration().property("name"), Ok(UNKNOWN)),
        Mutation::Sensitive => match source {
            Source::Pulumi => assert_eq!(
                preview.configuration().property("name"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
            ),
            _ => assert_eq!(preview.configuration().property("name"), Ok(UNKNOWN)),
        },
        Mutation::Malformed
        | Mutation::Truncated
        | Mutation::DuplicateField
        | Mutation::TrailingFragment => {}
    }
    assert!(!format!("{previews:?}").contains(SECRET_SENTINEL));
}

fn assert_duplicate_rejected(
    result: Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    source: Source,
) {
    match source {
        Source::CloudFormation => assert!(matches!(
            result,
            Err(DeclaredConfigPreviewError::CloudFormation(
                inventory_assessment::iac::cloudformation_resources::TemplateError::MalformedJson
            ))
        )),
        Source::Cdk => assert!(matches!(
            result,
            Err(DeclaredConfigPreviewError::CdkTemplate(
                inventory_assessment::iac::cloudformation_resources::TemplateError::MalformedJson
            ))
        )),
        Source::Pulumi => assert!(matches!(
            result,
            Err(DeclaredConfigPreviewError::Pulumi(
                inventory_assessment::iac::pulumi_export::PulumiError::DuplicateField
            ))
        )),
        Source::Terraform | Source::OpenTofu => {
            assert!(result.is_err(), "duplicate state field was accepted");
        }
    }
}

fn assert_explicit_configuration(source: DeclaredConfigSource, enabled: bool, count: u8) {
    let configuration = normalize_declared_configuration_for_source(
        source,
        "aws_s3_bucket",
        BTreeMap::from([
            (
                "enabled".to_owned(),
                inventory_assessment::iac::declared_config::RawValue::boolean(enabled),
            ),
            (
                "count".to_owned(),
                inventory_assessment::iac::declared_config::RawValue::number(count.into()),
            ),
            (
                "nullable".to_owned(),
                inventory_assessment::iac::declared_config::RawValue::null(),
            ),
            (
                "unsupported".to_owned(),
                inventory_assessment::iac::declared_config::RawValue::unsupported_expression(),
            ),
        ]),
    );
    let Ok(configuration) = configuration else {
        panic!("explicit {source:?} configuration was rejected: {configuration:?}");
    };
    assert_eq!(configuration.resource_type(), "aws_s3_bucket");
    assert_eq!(
        configuration.property("enabled"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(
            enabled
        )))
    );
    assert!(matches!(
        configuration.property("count"),
        Ok(DeclaredPropertyValue::Known(DeclaredValue::Number(value)))
            if value.as_u64() == Some(u64::from(count))
    ));
    assert_eq!(
        configuration.property("nullable"),
        Ok(DeclaredPropertyValue::ExplicitNull)
    );
    assert_eq!(
        configuration.property("omitted"),
        Ok(DeclaredPropertyValue::Absent)
    );
    assert_eq!(configuration.property("unsupported"), Ok(UNKNOWN));
}
