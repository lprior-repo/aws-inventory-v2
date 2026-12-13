use super::{converter_name, emit_input_setters};
use crate::model::{CodegenError, FieldModel, InputShape, ShapeModel, ShapeRef};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn emitted_source(input: &InputShape, shapes: &[ShapeModel]) -> Result<String, CodegenError> {
    let emission = emit_input_setters(input, shapes)?;
    Ok(format!(
        "{}\n{}",
        emission.support_source, emission.setter_source
    ))
}

fn field(id: u32, name: &str, sdk_name: &str, shape: ShapeRef, required: bool) -> FieldModel {
    let sdk_storage_type = shape.sdk_type.clone();
    FieldModel {
        id,
        name: name.to_owned(),
        json_name: None,
        xml_name: None,
        http_payload: false,
        sdk_name: Some(sdk_name.to_owned()),
        sdk_field_name: name.to_owned(),
        sdk_field_optional: !required,
        sdk_storage_type,
        sdk_variant_name: None,
        sdk_variant_payload_type: None,
        shape,
        required,
        deprecated: false,
        setter_deprecated: false,
    }
}

fn shape_ref(name: &str, kind: &str, sdk_type: &str) -> ShapeRef {
    ShapeRef {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type: sdk_type.to_owned(),
        streaming: false,
    }
}

fn converter(name: &str) -> String {
    format!("convert_{}", converter_name(name))
}

fn sts_input() -> InputShape {
    InputShape {
        operation: "AssumeRole".to_owned(),
        method: "assume_role".to_owned(),
        sdk_type: "aws_sdk_sts::operation::assume_role::AssumeRoleInput".to_owned(),
        fields: vec![field(
            41,
            "Tags",
            "tags",
            shape_ref(
                "com.amazonaws.sts#Tag",
                "structure",
                "aws_sdk_sts::types::Tag",
            ),
            false,
        )],
    }
}

fn sts_shapes() -> Vec<ShapeModel> {
    let string = || shape_ref("com.amazonaws.sts#String", "string", "String");
    vec![
        ShapeModel {
            name: "com.amazonaws.sts#Tag".to_owned(),
            kind: "structure".to_owned(),
            sdk_type: "aws_sdk_sts::types::Tag".to_owned(),
            streaming: false,
            members: vec![
                field(42, "Key", "key", string(), true),
                field(43, "Value", "value", string(), true),
            ],
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
            deprecated: false,
        },
        ShapeModel {
            name: "com.amazonaws.sts#String".to_owned(),
            kind: "string".to_owned(),
            sdk_type: "String".to_owned(),
            streaming: false,
            members: Vec::new(),
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
            deprecated: false,
        },
    ]
}

#[test]
fn emits_resolved_sts_sdk_structure_and_field_names() -> TestResult {
    let source = emitted_source(&sts_input(), &sts_shapes())?;
    assert!(source.contains("aws_sdk_sts::types::Tag::builder()"));
    assert!(source.contains("builder.set_tags"));
    let string_converter = converter("com.amazonaws.sts#String");
    assert!(source.contains(&format!(
        "builder.set_key(Some({string_converter}(field_value)?))"
    )));
    assert!(source.contains(&format!(
        "builder.set_value(Some({string_converter}(field_value)?))"
    )));
    assert!(source.contains(&format!("fn {string_converter}(")));
    assert!(
        source.contains(
            "let fields = inventory_sdk_runtime::operation_input_fields(&input, &[41])?;"
        )
    );
    assert!(source.contains("Ok(builder.build())"));
    assert!(source.contains("None => builder,"));
    assert!(source.contains("None => return Err(input_value_error"));
    assert!(!source.contains("None if false"));
    Ok(())
}

#[test]
fn optional_and_required_members_emit_distinct_missing_field_arms() -> TestResult {
    let optional = emitted_source(&sts_input(), &sts_shapes())?;
    assert!(optional.contains("None => builder,"));
    assert!(!optional.contains("None if false"));

    let mut required_input = sts_input();
    if let Some(field) = required_input.fields.first_mut() {
        field.required = true;
    }
    let required = emitted_source(&required_input, &sts_shapes())?;
    assert!(
        required
            .contains("None => return Err(input_value_error(\"missing required field Tags\")),")
    );
    assert!(!required.contains("None if false"));
    Ok(())
}

#[test]
fn empty_input_emits_no_mutability_or_unused_builder_binding() -> TestResult {
    let input = InputShape {
        operation: "ListThings".to_owned(),
        method: "list_things".to_owned(),
        sdk_type: "aws_sdk_example::operation::list_things::ListThingsInput".to_owned(),
        fields: Vec::new(),
    };
    let source = emitted_source(&input, &[])?;

    assert!(!source.contains("mut "));
    assert!(!source.contains("let builder"));
    assert!(!source.contains("None if false"));
    assert!(source.contains("inventory_sdk_runtime::operation_input_fields(&input, &[])?;"));
    assert!(!source.contains("let fields"));
    assert!(!source.contains("fn input_value_error"));
    Ok(())
}

#[test]
fn emits_error_mapping_for_fallible_sdk_structure_builders() -> Result<(), CodegenError> {
    let mut shapes = sts_shapes();
    if let Some(shape) = shapes
        .iter_mut()
        .find(|shape| shape.name == "com.amazonaws.sts#Tag")
    {
        shape.build_fallible = true;
    }
    let source = emitted_source(&sts_input(), &shapes)?;
    assert!(
        source.contains("builder.build().map_err(|error| input_value_error(error.to_string()))")
    );
    Ok(())
}

#[test]
fn emits_byte_stream_conversion_for_streaming_blobs() -> TestResult {
    let mut blob_ref = shape_ref(
        "com.amazonaws.s3#StreamingBlob",
        "blob",
        "aws_smithy_types::byte_stream::ByteStream",
    );
    blob_ref.streaming = true;
    let input = InputShape {
        operation: "PutObject".to_owned(),
        method: "put_object".to_owned(),
        sdk_type: "aws_sdk_s3::operation::put_object::PutObjectInput".to_owned(),
        fields: vec![field(13, "Body", "body", blob_ref.clone(), false)],
    };
    let blob = ShapeModel {
        name: blob_ref.name,
        kind: blob_ref.kind,
        sdk_type: blob_ref.sdk_type,
        streaming: true,
        members: Vec::new(),
        member: None,
        key: None,
        value: None,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    };
    let source = emitted_source(&input, &[blob])?;
    assert!(source.contains("ByteStream::from(value.clone())"));
    Ok(())
}

fn example_union_shape() -> ShapeModel {
    let mut payload = field(
        82,
        "Payload",
        "",
        shape_ref("example#String", "string", "String"),
        false,
    );
    payload.sdk_name = None;
    payload.sdk_variant_name = Some("RenamedPayload".to_owned());
    payload.sdk_variant_payload_type = Some("String".to_owned());
    let mut unit = field(
        83,
        "Marker",
        "",
        shape_ref("example#Unit", "unit", "()"),
        false,
    );
    unit.sdk_name = None;
    unit.sdk_variant_name = Some("Marker".to_owned());
    ShapeModel {
        name: "example#Choice".to_owned(),
        kind: "union".to_owned(),
        sdk_type: "aws_sdk_ec2::types::ExampleUnion".to_owned(),
        streaming: false,
        members: vec![payload, unit],
        member: None,
        key: None,
        value: None,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    }
}

fn example_leaf_shape(name: &str, kind: &str, sdk_type: &str) -> ShapeModel {
    ShapeModel {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type: sdk_type.to_owned(),
        streaming: false,
        members: Vec::new(),
        member: None,
        key: None,
        value: None,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    }
}

#[test]
fn emits_source_verified_payload_and_unit_union_variants() -> TestResult {
    let input = InputShape {
        operation: "Example".to_owned(),
        method: "example".to_owned(),
        sdk_type: "aws_sdk_ec2::operation::example::ExampleInput".to_owned(),
        fields: vec![field(
            81,
            "Choice",
            "choice",
            shape_ref(
                "example#Choice",
                "union",
                "aws_sdk_ec2::types::ExampleUnion",
            ),
            false,
        )],
    };
    let shapes = vec![
        example_union_shape(),
        example_leaf_shape("example#String", "string", "String"),
        example_leaf_shape("example#Unit", "unit", "()"),
    ];
    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains("ExampleUnion::RenamedPayload"));
    assert!(source.contains("ExampleUnion::Marker"));
    assert!(source.contains("unit union variant must be null"));
    Ok(())
}

#[test]
fn optional_fields_without_a_verified_setter_fail_closed_when_supplied() -> TestResult {
    let mut input = sts_input();
    if let Some(field) = input.fields.first_mut() {
        field.sdk_name = None;
    }
    let source = emitted_source(&input, &sts_shapes())?;
    assert!(source.contains("unsupported input field Tags"));
    assert!(!source.contains(&format!("fn {}(", converter("com.amazonaws.sts#Tag"))));
    assert!(!source.contains(&format!("fn {}(", converter("com.amazonaws.sts#String"))));
    assert!(!source.contains("use input_converters::*"));
    Ok(())
}

#[test]
fn required_fields_without_a_verified_setter_fail_generation() -> TestResult {
    let mut input = sts_input();
    if let Some(field) = input.fields.first_mut() {
        field.sdk_name = None;
        field.required = true;
    }
    assert!(emit_input_setters(&input, &sts_shapes()).is_err());
    Ok(())
}

#[test]
fn sparse_lists_and_boxed_fields_use_real_sdk_types() -> TestResult {
    let tag = shape_ref(
        "com.amazonaws.sts#Tag",
        "structure",
        "aws_sdk_sts::types::Tag",
    );
    let tag_list = ShapeRef {
        name: "com.amazonaws.sts#TagList".to_owned(),
        kind: "list".to_owned(),
        sdk_type: "Vec<::std::option::Option<aws_sdk_sts::types::Tag>>".to_owned(),
        streaming: false,
    };
    let mut owner = field(44, "Owner", "owner", tag.clone(), false);
    owner.sdk_storage_type =
        "::std::option::Option<::std::boxed::Box<aws_sdk_sts::types::Tag>>".to_owned();
    let input = InputShape {
        operation: "AssumeRole".to_owned(),
        method: "assume_role".to_owned(),
        sdk_type: "aws_sdk_sts::operation::assume_role::AssumeRoleInput".to_owned(),
        fields: vec![field(45, "Tags", "tags", tag_list.clone(), false), owner],
    };
    let mut shapes = sts_shapes();
    shapes.push(ShapeModel {
        name: tag_list.name,
        kind: tag_list.kind,
        sdk_type: tag_list.sdk_type,
        streaming: false,
        members: Vec::new(),
        member: Some(tag),
        key: None,
        value: None,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    });
    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains("inventory_core::record::Value::Null => Ok(None)"));
    assert!(source.contains(&format!(
        "builder.set_owner(Some(Box::new({}(field_value)?)))",
        converter("com.amazonaws.sts#Tag")
    )));
    Ok(())
}

fn dynamodb_put_item_fixture() -> (InputShape, Vec<ShapeModel>) {
    let string = shape_ref("com.amazonaws.dynamodb#String", "string", "String");
    let attribute = shape_ref(
        "com.amazonaws.dynamodb#AttributeValue",
        "union",
        "aws_sdk_dynamodb::types::AttributeValue",
    );
    let list = shape_ref(
        "com.amazonaws.dynamodb#AttributeValueList",
        "list",
        "Vec<aws_sdk_dynamodb::types::AttributeValue>",
    );
    let mut item = field(
        2,
        "Item",
        "item",
        shape_ref(
            "com.amazonaws.dynamodb#AttributeMap",
            "map",
            "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>",
        ),
        false,
    );
    item.sdk_storage_type =
        "Option<std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>>"
            .to_owned();
    let input = InputShape {
        operation: "PutItem".to_owned(),
        method: "put_item".to_owned(),
        sdk_type: "aws_sdk_dynamodb::operation::put_item::PutItemInput".to_owned(),
        fields: vec![
            field(1, "TableName", "table_name", string.clone(), true),
            item,
            field(
                3,
                "ReturnValues",
                "return_values",
                shape_ref(
                    "com.amazonaws.dynamodb#ReturnValue",
                    "enum",
                    "aws_sdk_dynamodb::types::ReturnValue",
                ),
                false,
            ),
        ],
    };
    let shapes = dynamodb_shapes(&string, &attribute, &list);
    (input, shapes)
}

fn dynamodb_shapes(string: &ShapeRef, attribute: &ShapeRef, list: &ShapeRef) -> Vec<ShapeModel> {
    vec![
        dynamodb_attribute_map_shape(string, attribute),
        dynamodb_attribute_union_shape(string, attribute, list),
        ShapeModel {
            name: list.name.clone(),
            kind: "list".to_owned(),
            sdk_type: list.sdk_type.clone(),
            members: Vec::new(),
            member: Some(attribute.clone()),
            key: None,
            value: None,
            streaming: false,
            enum_values: Vec::new(),
            build_fallible: false,
            deprecated: false,
        },
        example_leaf_shape(&string.name, &string.kind, &string.sdk_type),
        ShapeModel {
            name: "com.amazonaws.dynamodb#ReturnValue".to_owned(),
            kind: "enum".to_owned(),
            sdk_type: "aws_sdk_dynamodb::types::ReturnValue".to_owned(),
            members: Vec::new(),
            member: None,
            key: None,
            value: None,
            streaming: false,
            enum_values: vec!["NONE".to_owned(), "ALL_OLD".to_owned()],
            build_fallible: false,
            deprecated: false,
        },
    ]
}

fn dynamodb_attribute_map_shape(string: &ShapeRef, attribute: &ShapeRef) -> ShapeModel {
    ShapeModel {
        name: "com.amazonaws.dynamodb#AttributeMap".to_owned(),
        kind: "map".to_owned(),
        sdk_type: "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>"
            .to_owned(),
        members: Vec::new(),
        member: None,
        key: Some(string.clone()),
        value: Some(attribute.clone()),
        streaming: false,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    }
}

fn dynamodb_attribute_union_shape(
    string: &ShapeRef,
    attribute: &ShapeRef,
    list: &ShapeRef,
) -> ShapeModel {
    ShapeModel {
        name: attribute.name.clone(),
        kind: "union".to_owned(),
        sdk_type: attribute.sdk_type.clone(),
        members: vec![
            dynamodb_union_field(4, "S", string.clone(), "String"),
            dynamodb_union_field(
                5,
                "L",
                list.clone(),
                "Vec<aws_sdk_dynamodb::types::AttributeValue>",
            ),
        ],
        member: None,
        key: None,
        value: None,
        streaming: false,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    }
}

fn dynamodb_union_field(id: u32, variant: &str, shape: ShapeRef, payload: &str) -> FieldModel {
    let mut member = field(id, variant, "", shape, false);
    member.sdk_name = None;
    member.sdk_variant_name = Some(variant.to_owned());
    member.sdk_variant_payload_type = Some(payload.to_owned());
    member
}

#[test]
fn emits_pinned_dynamodb_put_item_input_setters_and_nested_shapes() -> TestResult {
    let (input, shapes) = dynamodb_put_item_fixture();
    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains(&format!(
        "builder.set_table_name(Some({}(field_value)?))",
        converter("com.amazonaws.dynamodb#String")
    )));
    assert!(source.contains(&format!(
        "builder.set_item(Some({}(field_value)?))",
        converter("com.amazonaws.dynamodb#AttributeMap")
    )));
    assert!(source.contains(&format!(
        "builder.set_return_values(Some({}(field_value)?))",
        converter("com.amazonaws.dynamodb#ReturnValue")
    )));
    assert!(source.contains(&format!(
        "AttributeValue::S({}(value)?)",
        converter("com.amazonaws.dynamodb#String")
    )));
    assert!(source.contains(&format!(
        "AttributeValue::L({}(value)?)",
        converter("com.amazonaws.dynamodb#AttributeValueList")
    )));
    assert!(source.contains("ReturnValue::from(value.as_str())"));
    Ok(())
}

#[test]
fn case_colliding_shape_names_emit_distinct_converters() -> TestResult {
    let upper = shape_ref("String", "string", "String");
    let lower = shape_ref("string", "string", "String");
    let input = InputShape {
        operation: "CollisionProbe".to_owned(),
        method: "collision_probe".to_owned(),
        sdk_type: "example::CollisionProbeInput".to_owned(),
        fields: vec![
            field(51, "Upper", "upper", upper.clone(), false),
            field(52, "Lower", "lower", lower.clone(), false),
        ],
    };
    let shapes = vec![
        example_leaf_shape(&upper.name, &upper.kind, &upper.sdk_type),
        example_leaf_shape(&lower.name, &lower.kind, &lower.sdk_type),
    ];
    let source = emitted_source(&input, &shapes)?;
    let upper_converter = converter("String");
    let lower_converter = converter("string");
    assert_ne!(upper_converter, lower_converter);
    assert!(source.contains(&format!("fn {upper_converter}(")));
    assert!(source.contains(&format!("fn {lower_converter}(")));
    assert!(source.contains(&format!("{upper_converter}(field_value)?")));
    assert!(source.contains(&format!("{lower_converter}(field_value)?")));
    Ok(())
}

fn large_input_fixture() -> (InputShape, Vec<ShapeModel>) {
    let shapes = (0u32..1199)
        .map(|index| {
            let name = format!("fixture#Node{index:04}");
            let next = index.saturating_add(1);
            let next_name = format!("fixture#Node{next:04}");
            let target = if index == 1198 {
                shape_ref(&next_name, "string", "String")
            } else {
                shape_ref(&next_name, "structure", "example::Node")
            };
            ShapeModel {
                name,
                kind: "structure".to_owned(),
                sdk_type: "example::Node".to_owned(),
                streaming: false,
                build_fallible: false,
                deprecated: false,
                members: vec![field(2, "Next", "next", target, false)],
                member: None,
                key: None,
                value: None,
                enum_values: Vec::new(),
            }
        })
        .chain(std::iter::once(example_leaf_shape(
            "fixture#Node1199",
            "string",
            "String",
        )))
        .collect();
    let input = InputShape {
        operation: "LargeFixture".to_owned(),
        method: "large_fixture".to_owned(),
        sdk_type: "example::LargeFixtureInput".to_owned(),
        fields: vec![field(
            1,
            "Root",
            "root",
            shape_ref("fixture#Node0000", "structure", "example::Node"),
            false,
        )],
    };
    (input, shapes)
}

#[test]
fn large_converter_graph_emits_bounded_deterministic_files() -> TestResult {
    let (input, shapes) = large_input_fixture();
    let emission = emit_input_setters(&input, &shapes)?;
    assert!(emission.support_source.contains("input_converters/mod.rs"));
    assert!(emission.setter_source.lines().count() < 900);
    assert!(emission.support_files.len() > 1);
    let repeated = emit_input_setters(&input, &shapes)?;
    assert_eq!(emission, repeated);
    assert!(
        emission
            .support_files
            .iter()
            .all(|file| file.contents.lines().count() <= 950)
    );
    assert!(
        emission
            .support_files
            .iter()
            .all(|file| file.relative_path.starts_with("input_converters"))
    );
    assert_eq!(
        emission
            .support_files
            .iter()
            .map(|file| file.contents.matches("pub(crate) fn convert_").count())
            .sum::<usize>(),
        1200
    );
    Ok(())
}

#[test]
fn recursive_shapes_emit_one_converter_without_recursive_codegen() -> TestResult {
    let shape_ref = ShapeRef {
        name: "example#Recursive".to_owned(),
        kind: "structure".to_owned(),
        sdk_type: "aws_sdk_ec2::types::Recursive".to_owned(),
        streaming: false,
    };
    let input = InputShape {
        operation: "Example".to_owned(),
        method: "example".to_owned(),
        sdk_type: "aws_sdk_ec2::operation::example::ExampleInput".to_owned(),
        fields: vec![FieldModel {
            id: 71,
            name: "Node".to_owned(),
            json_name: None,
            xml_name: None,
            http_payload: false,
            sdk_name: Some("node".to_owned()),
            sdk_field_name: "Node".to_owned(),
            sdk_field_optional: true,
            sdk_storage_type: shape_ref.sdk_type.clone(),
            sdk_variant_name: None,
            sdk_variant_payload_type: None,
            shape: shape_ref.clone(),
            required: false,
            deprecated: false,
            setter_deprecated: false,
        }],
    };
    let shape = ShapeModel {
        name: shape_ref.name.clone(),
        kind: shape_ref.kind.clone(),
        sdk_type: shape_ref.sdk_type.clone(),
        streaming: false,
        build_fallible: false,
        deprecated: false,
        members: vec![FieldModel {
            id: 72,
            name: "Child".to_owned(),
            json_name: None,
            xml_name: None,
            http_payload: false,
            sdk_name: Some("child".to_owned()),
            sdk_field_name: "Child".to_owned(),
            sdk_field_optional: true,
            sdk_storage_type: shape_ref.sdk_type.clone(),
            sdk_variant_name: None,
            sdk_variant_payload_type: None,
            shape: shape_ref,
            required: false,
            deprecated: false,
            setter_deprecated: false,
        }],
        member: None,
        key: None,
        value: None,
        enum_values: Vec::new(),
    };
    let source = emitted_source(&input, &[shape])?;
    assert_eq!(
        source
            .matches(&format!("fn {}(", converter("example#Recursive")))
            .count(),
        1
    );
    Ok(())
}
#[test]
fn emits_http_date_parsing_for_string_modeled_sdk_datetimes() -> TestResult {
    let expires = shape_ref("com.amazonaws.s3#Expires", "string", "String");
    let mut expires_field = field(9954, "Expires", "expires", expires.clone(), false);
    expires_field.sdk_storage_type = "Option<::aws_smithy_types::DateTime>".to_owned();
    let input = InputShape {
        operation: "PutObject".to_owned(),
        method: "put_object".to_owned(),
        sdk_type: "aws_sdk_s3::operation::put_object::PutObjectInput".to_owned(),
        fields: vec![expires_field],
    };
    let shapes = vec![example_leaf_shape(
        &expires.name,
        &expires.kind,
        &expires.sdk_type,
    )];

    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains(
        "aws_smithy_types::DateTime::from_str(value.as_str(), aws_smithy_types::date_time::Format::HttpDate)"
    ));
    assert!(source.contains(".map_err(|error| input_value_error(error.to_string()))?"));
    assert!(source.contains("_ => return Err(input_value_error(\"com.amazonaws.s3#Expires\"))"));
    Ok(())
}

#[test]
fn unit_converters_accept_null_and_preserve_sibling_input_members() -> TestResult {
    let unit = shape_ref("example#Unit", "unit", "()");
    let string = shape_ref("example#String", "string", "String");
    let input = InputShape {
        operation: "CreatePolicyStore".to_owned(),
        method: "create_policy_store".to_owned(),
        sdk_type:
            "aws_sdk_verifiedpermissions::operation::create_policy_store::CreatePolicyStoreInput"
                .to_owned(),
        fields: vec![
            field(83, "Marker", "marker", unit.clone(), false),
            field(84, "Name", "name", string.clone(), false),
        ],
    };
    let shapes = vec![
        example_leaf_shape(&unit.name, &unit.kind, &unit.sdk_type),
        example_leaf_shape(&string.name, &string.kind, &string.sdk_type),
    ];

    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains("Value::Null => Ok(())"));
    assert!(!source.contains("Value::Null(value)"));
    assert!(source.contains(&format!(
        "builder.set_marker(Some({}(field_value)?))",
        converter("example#Unit")
    )));
    assert!(source.contains(&format!(
        "builder.set_name(Some({}(field_value)?))",
        converter("example#String")
    )));
    Ok(())
}

#[test]
fn converter_names_are_snake_case_for_punctuated_shape_names() {
    for name in ["__string", "com.amazonaws.sts#Tag", "__integer"] {
        let converter = converter_name(name);
        assert!(!converter.contains("__"), "{converter}");
        assert!(!converter.starts_with('_'), "{converter}");
        assert!(!converter.ends_with('_'), "{converter}");
    }
    assert_ne!(converter_name("a.b"), converter_name("a_b"));
}

#[test]
fn unsparse_lists_pass_converter_paths_instead_of_closures() -> TestResult {
    let string = shape_ref("example#String", "string", "String");
    let list = ShapeRef {
        name: "example#StringList".to_owned(),
        kind: "list".to_owned(),
        sdk_type: "Vec<String>".to_owned(),
        streaming: false,
    };
    let input = InputShape {
        operation: "ListThings".to_owned(),
        method: "list_things".to_owned(),
        sdk_type: "aws_sdk_example::operation::list_things::ListThingsInput".to_owned(),
        fields: vec![field(1, "Names", "names", list.clone(), false)],
    };
    let mut shapes = vec![example_leaf_shape(
        &string.name,
        &string.kind,
        &string.sdk_type,
    )];
    shapes.push(ShapeModel {
        name: list.name,
        kind: list.kind,
        sdk_type: list.sdk_type,
        streaming: false,
        members: Vec::new(),
        member: Some(string),
        key: None,
        value: None,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    });
    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains(&format!(".map({})", converter("example#String"))));
    assert!(!source.contains("map(|value|"));
    Ok(())
}

#[test]
fn float32_conversion_uses_range_checked_runtime_narrowing() -> TestResult {
    let float = ShapeRef {
        name: "example#Ratio".to_owned(),
        kind: "float".to_owned(),
        sdk_type: "f32".to_owned(),
        streaming: false,
    };
    let input = InputShape {
        operation: "Tune".to_owned(),
        method: "tune".to_owned(),
        sdk_type: "aws_sdk_example::operation::tune::TuneInput".to_owned(),
        fields: vec![field(1, "Ratio", "ratio", float.clone(), false)],
    };
    let shapes = vec![example_leaf_shape(
        &float.name,
        &float.kind,
        &float.sdk_type,
    )];
    let source = emitted_source(&input, &shapes)?;
    assert!(source.contains(
        "inventory_sdk_runtime::narrow_f32(value.to_f64()).ok_or_else(|| input_value_error(\"example#Ratio\"))"
    ));
    assert!(!source.contains("parse::<f32>()"));
    assert!(!source.contains(" as f32"));
    Ok(())
}

#[test]
fn deprecated_shape_expect_is_scoped_to_its_converter() -> TestResult {
    let shape_ref = shape_ref("example#Legacy", "string", "String");
    let input = InputShape {
        operation: "ReadLegacy".to_owned(),
        method: "read_legacy".to_owned(),
        sdk_type: "aws_sdk_example::operation::read_legacy::ReadLegacyInput".to_owned(),
        fields: vec![field(1, "Legacy", "legacy", shape_ref.clone(), false)],
    };
    let mut shape = example_leaf_shape(&shape_ref.name, &shape_ref.kind, &shape_ref.sdk_type);
    shape.deprecated = true;
    let source = emitted_source(&input, &[shape])?;
    assert!(source.contains(&format!(
        "#[expect(deprecated, reason = \"AWS marks this API deprecated; inventory still exercises it\")]\nfn {}",
        converter("example#Legacy")
    )));
    assert!(!source.contains("#[allow(deprecated)]"));
    Ok(())
}

#[test]
fn wide_input_validation_sorts_the_allowlist_only() {
    let fields = [99, 41, 7, 4, 6, 10, 11, 13].map(|id| {
        field(
            id,
            "Value",
            "value",
            shape_ref("com.amazonaws.sts#String", "string", "String"),
            false,
        )
    });
    assert_eq!(
        super::input_validation(&fields),
        "inventory_sdk_runtime::operation_input_fields_sorted(&input, &[4, 6, 7, 10, 11, 13, 41, 99])?"
    );
}

#[test]
fn single_owned_text_input_preserves_missing_and_type_errors() -> TestResult {
    let text = shape_ref("example#String", "string", "String");
    let shapes = [example_leaf_shape(&text.name, &text.kind, &text.sdk_type)];
    for required in [true, false] {
        let input = InputShape {
            fields: vec![field(41, "Token", "token", text.clone(), required)],
            ..sts_input()
        };
        let emitted = emit_input_setters(&input, &shapes)?;
        assert!(emitted.support_source.is_empty());
        assert!(
            emitted
                .setter_source
                .contains("operation_text_input(input, 41, \"example#String\")?")
        );
        assert!(
            emitted
                .setter_source
                .contains("builder.set_token(Some(value))")
        );
        assert_eq!(
            emitted
                .setter_source
                .contains("missing required field Token"),
            required
        );
        assert_eq!(emitted.setter_source.contains("None => builder"), !required);
    }
    Ok(())
}
