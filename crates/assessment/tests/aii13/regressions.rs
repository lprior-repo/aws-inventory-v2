use std::collections::BTreeMap;
use std::error::Error;

use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_resources::{TemplateError, parse_template};
use inventory_assessment::iac::declared_config::{
    ConfiguredValue, DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
    DeclaredConfigPreviewInput, DeclaredConfigSource, DeclaredPropertyValue, DeclaredValue,
    RawProperty, RawValue, UnknownReason, normalize_declared_configuration,
    normalize_declared_configuration_for_source, parse_declared_value,
    preview_declared_configurations,
};
use inventory_assessment::iac::git_source::{SourceKind, parse_source_provenance};
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, visit_cloudformation_associations,
};

const BUCKET: &str = "AWS::S3::Bucket";
const VALUES: &str = "Values";

fn assert_terraform_expression(case: &str, expression: &str, expected: UnknownReason) {
    const PAYLOAD: &str = "lex_payload";
    let raw = RawValue::from_terraform_expression(expression);
    assert!(
        !format!("{raw:?}").contains(PAYLOAD),
        "{case}: raw value echoed expression payload"
    );
    let configured = parse_declared_value("aws_s3_bucket", "bucket", RawProperty::Present(raw));
    assert!(
        matches!(&configured, ConfiguredValue::Unknown(reason) if reason == &expected),
        "{case}: expected unknown with reason {expected:?}"
    );
    assert!(
        !format!("{configured:?}").contains(PAYLOAD),
        "{case}: configured value echoed expression payload"
    );
}

#[test]
fn iac_i13_ignores_hcl_comment_contents_when_framing_expressions() {
    for (case, expression) in [
        ("brace in block comment", "${1 /* { lex_payload */ + 1}"),
        ("quote in block comment", r#"${/* " lex_payload */ var.x}"#),
        ("hash comment before LF", "${var.x # \" } { lex_payload\n}"),
        (
            "slash comment before CRLF",
            "${var.x // \" } { lex_payload\r\n}",
        ),
        ("comment markers in quotes", r#"${"/* # // } lex_payload"}"#),
    ] {
        assert_terraform_expression(case, expression, UnknownReason::UnsupportedExpression);
    }
}

#[test]
fn iac_i13_rejects_truncated_hcl_comments_and_expression_frames() {
    for (case, expression) in [
        (
            "no closing brace after block comment",
            "${var.x /* } lex_payload */",
        ),
        ("truncated block terminator", "${var.x /* } lex_payload *"),
        ("hash comment reaches EOF", "${var.x # } lex_payload"),
        ("slash comment reaches EOF", "${var.x // } lex_payload"),
        (
            "no closing brace after hash comment",
            "${var.x # } lex_payload\n",
        ),
        (
            "no closing brace after slash comment",
            "${var.x // } lex_payload\r\n",
        ),
        (
            "truncation after a complete frame",
            "${var.x}${var.y /* } lex_payload",
        ),
    ] {
        assert_terraform_expression(case, expression, UnknownReason::InvalidDeclaration);
    }
}

#[test]
fn iac_i13_classifies_nested_hcl_interpolations_and_recovers_after_malformed_frames() {
    for (case, expression, expected) in [
        (
            "comment marker in nested template string",
            r#"${"${format("%s", "/*")}"}"#,
            UnknownReason::UnsupportedExpression,
        ),
        (
            "truncated nested template string",
            r##"${"${format("%s", "/*")}""##,
            UnknownReason::InvalidDeclaration,
        ),
        (
            "opening brace in nested template string",
            r#"${"${"{"}"}"#,
            UnknownReason::UnsupportedExpression,
        ),
        (
            "truncated nested brace template string",
            r##"${"${"{"}""##,
            UnknownReason::InvalidDeclaration,
        ),
        (
            "escaped template marker in interpolation",
            r#"${"$${literal}"}"#,
            UnknownReason::UnsupportedExpression,
        ),
        (
            "valid interpolation after malformed frames",
            "${var.recovered}",
            UnknownReason::UnsupportedExpression,
        ),
    ] {
        assert_terraform_expression(case, expression, expected);
    }
}

#[test]
fn iac_i13_carries_custom_cloudformation_type_through_source_association()
-> Result<(), Box<dyn Error>> {
    let template = br#"{"Resources":{"Example":{"Type":"Custom::Foo--Bar"}}}"#;
    let provenance = parse_source_provenance(
        "https://example.com/inventory",
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "stacks/custom.json",
        SourceKind::CloudFormation,
    )?;
    let expected = provenance.key();
    let mut linked_configuration = None;
    visit_cloudformation_associations(
        ArtifactFile {
            path: expected.path,
            bytes: template,
        },
        expected.repository,
        expected.revision,
        Some(&provenance),
        |association| match association {
            DeclarationAssociation::SourceLinked(linked) => {
                assert_eq!(linked.source(), expected);
                assert_eq!(linked.kind(), SourceKind::CloudFormation);
                assert_eq!(linked.declaration().logical_id.as_str(), "Example");
                linked_configuration = Some(normalize_declared_configuration(
                    linked.declaration().resource_type.as_str(),
                    BTreeMap::new(),
                ));
            }
            DeclarationAssociation::SourceUnknown { artifact_path, .. } => {
                assert_eq!(artifact_path, expected.path);
            }
        },
    )?;
    let configuration =
        linked_configuration.ok_or("CloudFormation declaration did not link to its source")??;
    assert_eq!(configuration.resource_type(), "Custom::Foo--Bar");

    let invalid = br#"{"Resources":{"Example":{"Type":"Custom::Foo.Bar"}}}"#;
    assert_eq!(
        parse_template(invalid),
        Err(TemplateError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::CloudFormation,
            "Custom::Foo.Bar",
            BTreeMap::new(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    Ok(())
}

fn malformed_children(count: usize) -> impl ExactSizeIterator<Item = RawValue> {
    (0..count).map(|index| {
        if index == 0 {
            RawValue::from_terraform_expression("${var.x")
        } else {
            RawValue::null()
        }
    })
}

fn parse_array(array: RawValue) -> ConfiguredValue {
    parse_declared_value(BUCKET, VALUES, RawProperty::Present(array))
}

fn null_children(count: usize) -> impl ExactSizeIterator<Item = RawValue> {
    (0..count).map(|_| RawValue::null())
}

#[test]
fn iac_i13_collection_node_budget_counts_array_at_exact_limit() {
    let constructors: [fn(usize) -> RawValue; 2] = [
        |count| RawValue::array(null_children(count).collect()),
        |count| RawValue::array_from_iter(null_children(count)),
    ];
    for array in constructors {
        assert!(matches!(
            parse_array(array(4095)),
            ConfiguredValue::Known(DeclaredValue::Array(values))
                if values.len() == 4095
                    && values.iter().all(|value| *value == ConfiguredValue::ExplicitNull)
        ));
        assert_eq!(
            parse_array(array(4096)),
            ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded)
        );
    }
}

#[test]
fn iac_i13_collection_error_precedence_does_not_depend_on_input_representation() {
    let boxed = |count| parse_array(RawValue::array(malformed_children(count).collect()));
    let sized = |count| parse_array(RawValue::array_from_iter(malformed_children(count)));
    let unsized_stream = |count| {
        let mut children = malformed_children(count);
        parse_array(RawValue::array_from_iter(std::iter::from_fn(move || {
            children.next()
        })))
    };
    let malformed = ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration);
    assert_eq!(boxed(4095), malformed);
    assert_eq!(sized(4095), malformed);
    assert_eq!(unsized_stream(4095), malformed);

    let at_conflict = boxed(4096);
    assert!(matches!(
        at_conflict,
        ConfiguredValue::Unknown(
            UnknownReason::InvalidDeclaration | UnknownReason::ValueLimitExceeded
        )
    ));
    assert_eq!(sized(4096), at_conflict);
    assert_eq!(unsized_stream(4096), at_conflict);
}

#[test]
fn iac_i13_configuration_node_budget_counts_property_and_array_at_exact_limit()
-> Result<(), DeclaredConfigError> {
    let configuration = |nulls| {
        normalize_declared_configuration(
            BUCKET,
            BTreeMap::from([(
                String::from(VALUES),
                RawValue::array_from_iter(null_children(nulls)),
            )]),
        )
    };
    let accepted = configuration(4094)?;
    assert!(matches!(
        accepted.property(VALUES)?,
        DeclaredPropertyValue::Known(DeclaredValue::Array(values))
            if values.len() == 4094
                && values.iter().all(|value| *value == ConfiguredValue::ExplicitNull)
    ));
    assert!(matches!(
        configuration(4095),
        Err(DeclaredConfigError::ConfigurationLimitExceeded)
    ));
    Ok(())
}

#[test]
fn depth_cutoff_placeholders_count_toward_the_configuration_budget() -> Result<(), Box<dyn Error>> {
    let preview = |count| {
        let mut nested = serde_json::Value::Array(vec![serde_json::Value::Null; count]);
        for _ in 1..8 {
            nested = serde_json::Value::Array(vec![nested]);
        }
        let template = serde_json::json!({"Resources": {"Bucket": {
            "Type": BUCKET,
            "Properties": {"a": true, "b": true, "c": true, "d": true, "e": true, "f": nested}
        }}});
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            template.to_string().as_bytes(),
        ))
    };
    let exact = preview(4077)?;
    assert!(matches!(
        exact[0].configuration().property("a")?,
        DeclaredPropertyValue::Known(DeclaredValue::Boolean(true))
    ));
    assert!(matches!(
        preview(4078),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded
        ))
    ));
    assert_eq!(preview(4077)?, exact);
    Ok(())
}

#[test]
fn depth_cutoff_sibling_arrays_share_the_configuration_budget() -> Result<(), Box<dyn Error>> {
    const NULLS_PER_EXACT_ARRAY: usize = 2_034;

    let preview = |left_nulls, right_nulls| {
        let depth_limited_array = |nulls| {
            let mut value = serde_json::Value::Array(vec![serde_json::Value::Null; nulls]);
            for _ in 1..8 {
                value = serde_json::Value::Array(vec![value]);
            }
            value
        };
        let template = serde_json::json!({"Resources": {"Bucket": {
            "Type": BUCKET,
            "Properties": {
                "a": true,
                "b": true,
                "c": true,
                "d": true,
                "e": true,
                "f": depth_limited_array(left_nulls),
                "g": depth_limited_array(right_nulls),
            }
        }}});
        let bytes = template.to_string();
        preview_declared_configurations(DeclaredConfigPreviewInput::CloudFormation(
            bytes.as_bytes(),
        ))
    };

    let exact = preview(NULLS_PER_EXACT_ARRAY, NULLS_PER_EXACT_ARRAY)?;
    assert_eq!(exact.len(), 1);
    assert_eq!(
        exact[0].configuration().property("a")?,
        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))
    );
    for property in ["f", "g"] {
        assert_eq!(
            exact[0].configuration().property(property)?,
            DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded)
        );
    }

    assert!(matches!(
        preview(NULLS_PER_EXACT_ARRAY, NULLS_PER_EXACT_ARRAY + 1),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded
        ))
    ));
    Ok(())
}

#[test]
fn iac_i13_typed_terraform_and_tofu_configuration_replay_ignores_state()
-> Result<(), Box<dyn Error>> {
    let state = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{"id":"bucket-1","attributes":{"known":false,"nullable":null,"omitted":true,"stale":"state-only"}}]}]}"#;
    let sources = [
        (
            DeclaredConfigSource::Terraform,
            DeclaredConfigPreviewInput::Terraform(state),
        ),
        (
            DeclaredConfigSource::OpenTofu,
            DeclaredConfigPreviewInput::OpenTofu(state),
        ),
    ];

    for (source, preview_input) in sources {
        let state_previews = preview_declared_configurations(preview_input)?;
        let [state_preview] = state_previews.as_ref() else {
            return Err("expected one state declaration".into());
        };
        for property in ["known", "nullable", "omitted", "stale"] {
            assert_eq!(
                state_preview.configuration().property(property),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source:?}: state-only property {property} must not be inferred"
            );
        }

        let typed_properties = || {
            BTreeMap::from([
                (String::from("known"), RawValue::boolean(true)),
                (String::from("nullable"), RawValue::null()),
            ])
        };
        let explicit = normalize_declared_configuration_for_source(
            source,
            "aws_s3_bucket",
            typed_properties(),
        )?;
        assert_eq!(
            explicit.property("known"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
        );
        assert_eq!(
            explicit.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull)
        );
        for property in ["omitted", "stale"] {
            assert_eq!(
                explicit.property(property),
                Ok(DeclaredPropertyValue::Absent),
                "{source:?}: omitted typed property {property} must not inherit state"
            );
        }
        assert_eq!(
            normalize_declared_configuration_for_source(
                source,
                "aws_s3_bucket",
                typed_properties(),
            )?,
            explicit,
            "{source:?}: typed configuration replay must be independent of prior state"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_terraform_sensitive_depth_cutoff_preserves_siblings_and_recovers()
-> Result<(), Box<dyn Error>> {
    const SIBLING_COUNT: usize = 40;
    const DEPTH_CUTOFF_CHILDREN: usize = 4_006;

    let state =
        |children, indices, quota_bytes: Option<usize>| -> Result<Vec<u8>, serde_json::Error> {
            let mut marked = serde_json::Value::Array(vec![serde_json::Value::Null; children]);
            for _ in 0..7 {
                marked = serde_json::Value::Array(vec![marked]);
            }
            let mut attributes = serde_json::Map::from_iter(
                (0..SIBLING_COUNT)
                    .map(|index| (format!("sibling{index:02}"), serde_json::Value::Bool(true)))
                    .chain([(String::from("marked"), marked)]),
            );
            if let Some(bytes) = quota_bytes {
                attributes.insert(
                    String::from("quota"),
                    serde_json::Value::String("x".repeat(bytes)),
                );
            }
            let sensitive_path = serde_json::Value::Array(
                std::iter::once(serde_json::json!({"type": "get_attr", "value": "marked"}))
                    .chain((0..indices).map(|_| serde_json::json!({"type": "index", "value": 0})))
                    .collect(),
            );
            serde_json::to_vec(&serde_json::json!({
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
                        "sensitive_attributes": [sensitive_path],
                    }],
                }],
            }))
        };
    let sources: [(
        &str,
        fn(&[u8]) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>,
    ); 2] = [
        ("Terraform", |bytes| {
            preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(bytes))
        }),
        ("OpenTofu", |bytes| {
            preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(bytes))
        }),
    ];
    let exact = state(DEPTH_CUTOFF_CHILDREN, 0, None)?;
    let one_more_child = state(DEPTH_CUTOFF_CHILDREN + 1, 0, None)?;
    let marked_below_cutoff = state(1, 8, None)?;
    let over_input = state(DEPTH_CUTOFF_CHILDREN, 8, None)?;
    let over_quota = state(DEPTH_CUTOFF_CHILDREN, 0, Some(16_384))?;

    for (source, preview) in sources {
        assert_eq!(
            preview(&over_input),
            Err(DeclaredConfigPreviewError::InputLimitExceeded)
        );
        for input in [&exact, &one_more_child, &marked_below_cutoff] {
            let accepted = preview(input)?;
            let [declaration] = accepted.as_ref() else {
                return Err(format!("{source}: expected one declaration").into());
            };
            assert_eq!(declaration.declaration_id(), "aws_s3_bucket.bucket[0]");
            assert_eq!(
                declaration.configuration().property("marked"),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                )),
                "{source}: state-only payload remains unknown at the depth cutoff"
            );
            for index in 0..SIBLING_COUNT {
                assert_eq!(
                    declaration
                        .configuration()
                        .property(&format!("sibling{index:02}")),
                    Ok(DeclaredPropertyValue::Unknown(
                        &UnknownReason::UnsupportedExpression
                    )),
                    "{source}: state-only sibling {index} must not be inferred"
                );
            }
        }

        let accepted = preview(&exact)?;
        assert_eq!(
            preview(&over_quota),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )),
            "{source}: an actual value-byte quota violation must reject the configuration"
        );
        assert_eq!(
            preview(&exact),
            Ok(accepted),
            "{source}: exact-budget preview must recover after quota rejection"
        );
    }
    Ok(())
}

#[test]
fn iac_i13_cdk_preview_shares_declared_id_budget_across_stacks() -> Result<(), Box<dyn Error>> {
    const RESOURCE_COUNT: usize = 64;
    const STACK_ID_LEN: usize = 131_060;
    const ID_BUDGET: usize = 16 * 1024 * 1024;
    const PER_STACK_ID_BYTES: usize = 8 * 1024 * 1024;

    let template = |long_id: bool| -> Result<Vec<u8>, serde_json::Error> {
        let resources = serde_json::Map::from_iter((0..RESOURCE_COUNT).map(|index| {
            let logical_id = if long_id && index == RESOURCE_COUNT - 1 {
                format!("Resource{index:03}0")
            } else {
                format!("Resource{index:03}")
            };
            (
                logical_id,
                serde_json::json!({"Type": BUCKET, "Properties": {"index": index}}),
            )
        }));
        serde_json::to_vec(&serde_json::json!({"Resources": resources}))
    };
    let template_bytes = template(false)?;
    let one_byte_over_template_bytes = template(true)?;
    let files = [
        ArtifactFile {
            path: "template.json",
            bytes: &template_bytes,
        },
        ArtifactFile {
            path: "template-long.json",
            bytes: &one_byte_over_template_bytes,
        },
    ];
    let assembly = |stacks: &[(&str, &str)]| -> Result<Vec<u8>, serde_json::Error> {
        let artifacts = serde_json::Map::from_iter(stacks.iter().map(|(artifact_id, path)| {
            (
                String::from(*artifact_id),
                serde_json::json!({
                    "type": "aws:cloudformation:stack",
                    "properties": {"templateFile": path},
                }),
            )
        }));
        serde_json::to_vec(&serde_json::json!({"artifacts": artifacts}))
    };

    let stack_a_id = "A".repeat(STACK_ID_LEN);
    let stack_b_id = "B".repeat(STACK_ID_LEN);
    let stack_a = assembly(&[(stack_a_id.as_str(), "template.json")])?;
    let stack_a_previews = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: &stack_a,
        files: &files,
    })?;
    assert_eq!(stack_a_previews.len(), RESOURCE_COUNT);
    assert_eq!(
        stack_a_previews
            .iter()
            .map(|preview| preview.declaration_id().len())
            .sum::<usize>(),
        PER_STACK_ID_BYTES
    );
    drop(stack_a_previews);

    let stack_b = assembly(&[(stack_b_id.as_str(), "template-long.json")])?;
    let stack_b_previews = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: &stack_b,
        files: &files,
    })?;
    assert_eq!(stack_b_previews.len(), RESOURCE_COUNT);
    assert_eq!(
        stack_b_previews
            .iter()
            .map(|preview| preview.declaration_id().len())
            .sum::<usize>(),
        PER_STACK_ID_BYTES + 1
    );
    drop(stack_b_previews);

    let exact_manifest = assembly(&[
        (stack_b_id.as_str(), "template.json"),
        (stack_a_id.as_str(), "template.json"),
    ])?;
    let exact_input_bytes = exact_manifest.len()
        + files
            .iter()
            .map(|file| file.path.len() + file.bytes.len())
            .sum::<usize>();
    assert!(exact_input_bytes < ID_BUDGET);
    let exact = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: &exact_manifest,
        files: &files,
    })?;
    assert_eq!(exact.len(), 2 * RESOURCE_COUNT);
    for (rows, stack_id) in exact
        .chunks_exact(RESOURCE_COUNT)
        .zip([stack_b_id.as_str(), stack_a_id.as_str()])
    {
        for (index, preview) in rows.iter().enumerate() {
            let resource = format!("/Resource{index:03}");
            assert_eq!(
                preview.declaration_id().strip_prefix(stack_id),
                Some(resource.as_str())
            );
            assert_eq!(
                preview.configuration().property("index"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Number(
                    serde_json::Number::from(index),
                )))
            );
        }
    }
    assert_eq!(
        exact
            .iter()
            .map(|preview| preview.declaration_id().len())
            .sum::<usize>(),
        ID_BUDGET
    );
    drop(exact);

    let over_manifest = assembly(&[
        (stack_b_id.as_str(), "template.json"),
        (stack_a_id.as_str(), "template-long.json"),
    ])?;
    let over_input_bytes = over_manifest.len()
        + files
            .iter()
            .map(|file| file.path.len() + file.bytes.len())
            .sum::<usize>();
    assert!(over_input_bytes < ID_BUDGET);
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: &over_manifest,
            files: &files,
        }),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded,
        ))
    );
    Ok(())
}

fn cdk_value_node_template(nulls: usize, enabled: bool) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&serde_json::json!({
        "Resources": {"Bucket": {"Type": BUCKET, "Properties": {"Payload": {
            "Values": vec![serde_json::Value::Null; nulls],
            "Enabled": enabled,
        }}}},
    }))
}

fn assert_cdk_value_node_preview(
    preview: &DeclaredConfigPreview,
    id: &str,
    nulls: usize,
    enabled: bool,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(preview.declaration_id(), id);
    assert_eq!(preview.configuration().resource_type(), BUCKET);
    let DeclaredPropertyValue::Known(DeclaredValue::Object(payload)) =
        preview.configuration().property("Payload")?
    else {
        return Err(format!("{id}: expected a known payload object").into());
    };
    assert_eq!(payload.len(), 2, "{id}");
    assert_eq!(
        payload.get("Enabled"),
        Some(&ConfiguredValue::Known(DeclaredValue::Boolean(enabled))),
        "{id}"
    );
    assert!(
        matches!(
            payload.get(VALUES),
            Some(ConfiguredValue::Known(DeclaredValue::Array(values)))
                if values.len() == nulls
                    && values.iter().all(|value| *value == ConfiguredValue::ExplicitNull)
        ),
        "{id}: expected {nulls} explicit nulls"
    );
    Ok(())
}

#[test]
fn iac_i13_cdk_preview_shares_projected_value_node_budget_and_recovers()
-> Result<(), Box<dyn Error>> {
    const NODE_LIMIT: usize = 65_536;
    const SHARED_STACK_COUNT: usize = 32;
    const SHARED_STACK_NODES: usize = 2_047;
    const TAIL_STACK_NODES: usize = NODE_LIMIT - SHARED_STACK_COUNT * SHARED_STACK_NODES;
    const PROPERTY_SLOT: usize = 1;
    const PAYLOAD_OBJECT: usize = 1;
    const VALUES_ARRAY: usize = 1;
    const ENABLED_BOOLEAN: usize = 1;
    const NON_NULL_NODES: usize = PROPERTY_SLOT + PAYLOAD_OBJECT + VALUES_ARRAY + ENABLED_BOOLEAN;
    const SHARED_NULLS: usize = SHARED_STACK_NODES - NON_NULL_NODES;
    const TAIL_NULLS: usize = TAIL_STACK_NODES - NON_NULL_NODES;
    const OVER_TAIL_NULLS: usize = TAIL_NULLS + 1;

    let shared = cdk_value_node_template(SHARED_NULLS, true)?;
    let stack_ids = || (1..=SHARED_STACK_COUNT).rev();
    let artifacts = serde_json::Map::from_iter(
        stack_ids()
            .map(|index| (format!("Stack{index:02}"), "shared.json"))
            .chain([(String::from("Tail"), "tail.json")])
            .map(|(id, path)| {
                (
                    id,
                    serde_json::json!({
                        "type": "aws:cloudformation:stack", "properties": {"templateFile": path},
                    }),
                )
            }),
    );
    let manifest = serde_json::to_vec(&serde_json::json!({"artifacts": artifacts}))?;
    let preview = |tail: &[u8]| {
        let files = [
            ArtifactFile {
                path: "shared.json",
                bytes: &shared,
            },
            ArtifactFile {
                path: "tail.json",
                bytes: tail,
            },
        ];
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: &manifest,
            files: &files,
        })
    };
    let assert_accepted = |tail_enabled| -> Result<(), Box<dyn Error>> {
        let tail = cdk_value_node_template(TAIL_NULLS, tail_enabled)?;
        let accepted = preview(&tail)?;
        let Some((present_tail, stacks)) = accepted.split_last() else {
            return Err("missing exact-budget CDK previews".into());
        };
        assert_eq!(stacks.len(), SHARED_STACK_COUNT);
        for (row, index) in stacks.iter().zip(stack_ids()) {
            assert_cdk_value_node_preview(
                row,
                &format!("Stack{index:02}/Bucket"),
                SHARED_NULLS,
                true,
            )?;
        }
        assert_cdk_value_node_preview(present_tail, "Tail/Bucket", TAIL_NULLS, tail_enabled)
    };

    assert_accepted(true)?;
    let over = cdk_value_node_template(OVER_TAIL_NULLS, true)?;
    for _ in 0..2 {
        assert_eq!(
            preview(&over),
            Err(DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            ))
        );
    }
    assert_accepted(false)
}

#[test]
fn iac_i13_cdk_preview_rejects_repeated_large_stack_id_expansion() -> Result<(), Box<dyn Error>> {
    const RESOURCE_COUNT: usize = 100;
    let resources = serde_json::Map::from_iter((0..RESOURCE_COUNT).map(|index| {
        (
            format!("Resource{index:03}"),
            serde_json::json!({"Type": BUCKET}),
        )
    }));
    let template = serde_json::to_vec(&serde_json::json!({"Resources": resources}))?;
    let files = [ArtifactFile {
        path: "template.json",
        bytes: &template,
    }];
    let manifest = |artifact_id: &str| -> Result<Vec<u8>, serde_json::Error> {
        let artifacts = serde_json::Map::from_iter([(
            String::from(artifact_id),
            serde_json::json!({
                "type": "aws:cloudformation:stack",
                "properties": {"templateFile": "template.json"},
            }),
        )]);
        serde_json::to_vec(&serde_json::json!({"artifacts": artifacts}))
    };

    let control_manifest = manifest("Stack")?;
    let control = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: &control_manifest,
        files: &files,
    })?;
    assert_eq!(control.len(), RESOURCE_COUNT);
    assert_eq!(
        control.first().map(|preview| preview.declaration_id()),
        Some("Stack/Resource000")
    );
    assert_eq!(
        control.last().map(|preview| preview.declaration_id()),
        Some("Stack/Resource099")
    );

    let large_stack_id = "S".repeat(1_500_000);
    let large_manifest = manifest(&large_stack_id)?;
    let expanded_id_bytes = large_stack_id.len().checked_mul(RESOURCE_COUNT);
    assert!(expanded_id_bytes.is_some_and(|bytes| bytes > 128 * 1024 * 1024));
    assert!(large_manifest.len() < 2_097_152);
    assert!(large_manifest.len() + template.len() + files[0].path.len() < 16 * 1024 * 1024);
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: &large_manifest,
            files: &files,
        }),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded,
        ))
    );
    Ok(())
}

fn cdk_repeated_property_path(index: usize) -> String {
    const PATH_SEGMENTS: usize = 64;
    let mut path = String::with_capacity(PATH_SEGMENTS * 2 + 4);
    path.push('a');
    for _ in 1..PATH_SEGMENTS - 1 {
        path.push_str(".a");
    }
    path.push('.');
    path.push_str(&format!("p{index:02}"));
    path
}

fn cdk_repeated_path_expansion_inputs(
    stack_count: usize,
    resource_count: usize,
    property_count: usize,
) -> Result<(Vec<u8>, Vec<u8>), serde_json::Error> {
    let resources = serde_json::Map::from_iter((0..resource_count).map(|resource_index| {
        let properties = serde_json::Map::from_iter((0..property_count).map(|property_index| {
            (
                cdk_repeated_property_path(property_index),
                serde_json::Value::Bool(true),
            )
        }));
        (
            format!("Resource{resource_index:03}"),
            serde_json::json!({"Type": BUCKET, "Properties": properties}),
        )
    }));
    let template = serde_json::to_vec(&serde_json::json!({"Resources": resources}))?;
    let manifest = serde_json::to_vec(&serde_json::json!({
        "artifacts": serde_json::Map::from_iter((0..stack_count).map(|stack_index| (
            format!("Stack{stack_index:04}"),
            serde_json::json!({
                "type": "aws:cloudformation:stack",
                "properties": {"templateFile": "template.json"},
            }),
        ))),
    }))?;
    Ok((manifest, template))
}

#[test]
fn iac_i13_cdk_preview_rejects_repeated_paths_and_recovers() -> Result<(), Box<dyn Error>> {
    const STACK_COUNT: usize = 1024;
    const RESOURCE_COUNT: usize = 4;
    const PROPERTY_COUNT: usize = 29;
    const BYTE_BUDGET: usize = 16 * 1024 * 1024;
    let (control_manifest, control_template) =
        cdk_repeated_path_expansion_inputs(1, RESOURCE_COUNT, PROPERTY_COUNT)?;
    let control_files = [ArtifactFile {
        path: "template.json",
        bytes: &control_template,
    }];
    let control = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: &control_manifest,
        files: &control_files,
    })?;
    assert_eq!(control.len(), RESOURCE_COUNT);
    assert!(matches!(
        control.first(),
        Some(preview)
            if preview.configuration().property(&cdk_repeated_property_path(0))
                == Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    ));

    let (manifest, template) =
        cdk_repeated_path_expansion_inputs(STACK_COUNT, RESOURCE_COUNT, PROPERTY_COUNT)?;
    let files = [ArtifactFile {
        path: "template.json",
        bytes: &template,
    }];
    let expanded_segments = STACK_COUNT * RESOURCE_COUNT * PROPERTY_COUNT * 64;
    assert!(expanded_segments > 7_500_000);
    assert!(STACK_COUNT <= 1024);
    assert!(manifest.len() < 2_097_152);
    assert!(RESOURCE_COUNT * STACK_COUNT <= 4096);
    assert!(template.len() * STACK_COUNT < 16_777_216);
    assert!(manifest.len() + template.len() + files[0].path.len() < BYTE_BUDGET);
    assert_eq!(
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: &manifest,
            files: &files,
        }),
        Err(DeclaredConfigPreviewError::Configuration(
            DeclaredConfigError::ConfigurationLimitExceeded,
        ))
    );

    let recovery_template =
        br#"{"Resources":{"Resource":{"Type":"AWS::S3::Bucket","Properties":{"enabled":true}}}}"#;
    let recovery_files = [ArtifactFile {
        path: "recovery.json",
        bytes: recovery_template,
    }];
    let recovery_manifest = br#"{"artifacts":{"Recovery":{"type":"aws:cloudformation:stack","properties":{"templateFile":"recovery.json"}}}}"#;
    let recovered = preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
        manifest: recovery_manifest,
        files: &recovery_files,
    })?;
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].declaration_id(), "Recovery/Resource");
    assert_eq!(
        recovered[0].configuration().property("enabled"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    Ok(())
}
