use std::path::PathBuf;

use crate::model::{
    CodegenError, FieldModel, InputShape, OperationModel, OutputShape, ServiceModel, ShapeModel,
    ShapeRef,
};

use super::{emit_output_conversion, emit_service_output_helpers};
#[path = "deprecation_tests.rs"]
mod deprecation_tests;
fn compile_rust_fixture(fixture: String) -> Result<(), Box<dyn std::error::Error>> {
    use std::process::Command;

    let directory = std::env::temp_dir().join(format!(
        "aws-output-helper-fixture-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&directory)?;
    let source_path = directory.join("fixture.rs");
    std::fs::write(&source_path, fixture)?;
    let executable = directory.join("fixture-tests");
    let compiled = Command::new("rustc")
        .arg("--edition=2021")
        .arg("--test")
        .arg(&source_path)
        .arg("-o")
        .arg(&executable)
        .output()?;
    if !compiled.status.success() {
        std::fs::remove_dir_all(&directory)?;
        return Err(format!(
            "rustc rejected emitted nested helper fixture: {}",
            String::from_utf8_lossy(&compiled.stderr)
        )
        .into());
    }
    let tested = Command::new(executable).output()?;
    std::fs::remove_dir_all(&directory)?;
    if !tested.status.success() {
        return Err(format!(
            "emitted nested helper behavior failed: {}",
            String::from_utf8_lossy(&tested.stderr)
        )
        .into());
    }
    Ok(())
}

fn reference(name: &str, kind: &str, sdk_type: &str) -> ShapeRef {
    ShapeRef {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type: sdk_type.to_owned(),
        streaming: false,
    }
}

fn field(id: u32, name: &str, sdk_name: &str, shape: ShapeRef, required: bool) -> FieldModel {
    FieldModel {
        id,
        name: name.to_owned(),
        json_name: None,
        xml_name: None,
        http_payload: false,
        sdk_name: Some(sdk_name.to_owned()),
        sdk_storage_type: shape.sdk_type.clone(),
        shape,
        sdk_field_name: sdk_name.to_owned(),
        sdk_field_optional: true,
        sdk_variant_name: None,
        sdk_variant_payload_type: None,
        required,
        deprecated: false,
        setter_deprecated: false,
    }
}

fn non_optional_field(
    id: u32,
    name: &str,
    sdk_name: &str,
    shape: ShapeRef,
    required: bool,
) -> FieldModel {
    let mut field = field(id, name, sdk_name, shape, required);
    field.sdk_field_optional = false;
    field
}

fn union_field(mut field: FieldModel, variant: &str, payload_type: Option<&str>) -> FieldModel {
    field.sdk_variant_name = Some(variant.to_owned());
    field.sdk_name = None;
    field.sdk_variant_payload_type = payload_type.map(str::to_owned);
    field
}

fn shape(
    name: &str,
    kind: &str,
    sdk_type: &str,
    members: Vec<FieldModel>,
    member: Option<ShapeRef>,
    key: Option<ShapeRef>,
    value: Option<ShapeRef>,
    enum_values: Vec<String>,
) -> ShapeModel {
    ShapeModel {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type: sdk_type.to_owned(),
        members,
        member,
        key,
        value,
        streaming: false,
        enum_values,
        build_fallible: false,
        deprecated: false,
    }
}

fn operation(service: &str, operation: &str, module: &str, output: OutputShape) -> OperationModel {
    OperationModel {
        service: service.to_owned(),
        operation: operation.to_owned(),
        aliases: Vec::new(),
        excluded_fields: Vec::new(),
        deprecated: false,
        sdk_crate: format!("aws_sdk_{service}"),
        sdk_module: module.to_owned(),
        method: module.to_owned(),
        input: InputShape {
            operation: operation.to_owned(),
            method: module.to_owned(),
            sdk_type: format!("aws_sdk_{service}::operation::{module}::{operation}Input"),
            fields: Vec::new(),
        },
        output,
        snapshot_wire_fields: Vec::new(),
        snapshot_source_fields: Vec::new(),
        completion_flag_field: None,
        completion_wire_field: None,
        wire_protocol: None,
    }
}

fn output_shape(sdk_type: &str, method: &str, fields: Vec<FieldModel>) -> OutputShape {
    OutputShape {
        operation: "DescribeInstances".to_owned(),
        method: method.to_owned(),
        sdk_type: sdk_type.to_owned(),
        deprecated: false,
        fields,
    }
}

fn service_model(
    service: &str,
    sdk_module: &str,
    operation: OperationModel,
    shapes: Vec<ShapeModel>,
) -> ServiceModel {
    ServiceModel {
        catalog_name: service.to_owned(),
        sdk_package: format!("aws-sdk-{service}"),
        sdk_version: None,
        sdk_crate: format!("aws_sdk_{service}"),
        sdk_module: sdk_module.to_owned(),
        model_path: PathBuf::from("pinned-model.json"),
        operations: vec![operation],
        shapes,
    }
}

fn leaf(name: &str, kind: &str, sdk_type: &str, enum_values: Vec<String>) -> ShapeModel {
    shape(name, kind, sdk_type, vec![], None, None, None, enum_values)
}

fn structure(name: &str, sdk_type: &str, members: Vec<FieldModel>) -> ShapeModel {
    shape(
        name,
        "structure",
        sdk_type,
        members,
        None,
        None,
        None,
        vec![],
    )
}

fn list(name: &str, sdk_type: &str, member: ShapeRef) -> ShapeModel {
    shape(
        name,
        "list",
        sdk_type,
        vec![],
        Some(member),
        None,
        None,
        vec![],
    )
}

fn ec2_shapes() -> Vec<ShapeModel> {
    let string = reference("String", "string", "String");
    let state = reference(
        "InstanceState",
        "string",
        "aws_sdk_ec2::types::InstanceState",
    );
    let instance = reference("Instance", "structure", "aws_sdk_ec2::types::Instance");
    let instances = reference("InstanceSet", "list", "Vec<aws_sdk_ec2::types::Instance>");
    let reservation = reference(
        "Reservation",
        "structure",
        "aws_sdk_ec2::types::Reservation",
    );
    vec![
        leaf("String", "string", "String", vec![]),
        leaf(
            "InstanceState",
            "string",
            state.sdk_type.as_str(),
            vec!["pending".to_owned()],
        ),
        structure(
            "Instance",
            instance.sdk_type.as_str(),
            vec![
                field(1001, "InstanceId", "instance_id", string.clone(), false),
                field(1002, "State", "state", state, false),
            ],
        ),
        list("InstanceSet", instances.sdk_type.as_str(), instance),
        structure(
            "Reservation",
            reservation.sdk_type.as_str(),
            vec![field(1101, "Instances", "instances", instances, false)],
        ),
        list(
            "ReservationSet",
            "Vec<aws_sdk_ec2::types::Reservation>",
            reservation,
        ),
        leaf(
            "ExtraData",
            "document",
            "aws_smithy_types::Document",
            vec![],
        ),
    ]
}

#[test]
fn emits_ec2_nested_lists_structures_enums_and_absence() -> Result<(), CodegenError> {
    let string = reference("String", "string", "String");
    let reservations = reference(
        "ReservationSet",
        "list",
        "Vec<aws_sdk_ec2::types::Reservation>",
    );
    let document = reference("ExtraData", "document", "aws_smithy_types::Document");
    let mut extra_data = non_optional_field(1203, "ExtraData", "extra_data", document, false);
    extra_data.sdk_field_name = "extension".to_owned();
    let fields = vec![
        field(1201, "Reservations", "reservations", reservations, false),
        field(1202, "NextToken", "next_token", string, false),
        extra_data,
    ];
    let sdk_output = output_shape(
        "aws_sdk_ec2::operation::describe_instances::DescribeInstancesOutput",
        "describe_instances",
        fields,
    );
    let mut operation = operation("ec2", "DescribeInstances", "describe_instances", sdk_output);
    operation.excluded_fields = vec![1202];
    let service = service_model("ec2", "ec2", operation.clone(), ec2_shapes());
    let source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut source, (_, generated)| {
            source.push_str(generated);
            source
        });
    assert!(source.contains("pub(super) fn convert_describe_instances"));
    assert!(source.contains("let excluded_fields: &[u32] = &[1202];"));
    assert!(source.contains(
        "if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())"
    ));
    assert!(source.contains("if let Some(member) = output.next_token.as_ref().filter"));
    assert!(source.contains("if let Some(member) = output.reservations.as_ref().filter"));
    assert!(source.contains("let member = &output.extension;"));
    assert!(source.contains("super::shared::output_shapes_000::convert_shape_0005(member, 0, exclusions, excluded_fields)"));
    assert!(helper_source.contains("convert_shape_0005"));
    assert!(
        helper_source.contains("convert_shape_0001(item, next_depth, exclusions, excluded_fields)")
    );
    assert!(helper_source.contains("FieldId::new(1001)"));
    assert!(helper_source.contains("convert_shape_0003(member, next_depth)"));
    assert!(helper_source.contains("Document::Null => Ok(inventory_core::record::Value::Null)"));
    assert_eq!(
        helpers.first().map(|(module, _)| module.as_str()),
        Some("output_shapes_000")
    );
    Ok(())
}
#[test]
fn operation_converters_reference_shared_shape_helpers() -> Result<(), CodegenError> {
    let make_field = || {
        field(
            1201,
            "Reservations",
            "reservations",
            reference(
                "ReservationSet",
                "list",
                "Vec<aws_sdk_ec2::types::Reservation>",
            ),
            false,
        )
    };
    let make_operation = |method: &str| {
        operation(
            "ec2",
            "DescribeInstances",
            method,
            output_shape(
                "aws_sdk_ec2::operation::describe_instances::DescribeInstancesOutput",
                method,
                vec![make_field()],
            ),
        )
    };
    let first = make_operation("describe_instances");
    let second = make_operation("describe_other");
    let service = service_model("ec2", "ec2", first.clone(), ec2_shapes());
    let first_source = emit_output_conversion(&service, &first)?;
    let second_source = emit_output_conversion(&service, &second)?;
    assert!(first_source.contains("super::shared::output_shapes_000::convert_shape_0004"));
    assert!(second_source.contains("super::shared::output_shapes_000::convert_shape_0004"));
    assert!(!first_source.contains("pub(super) fn convert_shape_"));
    assert!(!first_source.contains("\nuse "));
    Ok(())
}
#[test]
fn shape_helpers_distinguish_names_that_differ_only_by_case() -> Result<(), CodegenError> {
    let upper = reference("Color", "long", "i64");
    let lower = reference("color", "long", "i64");
    let operation = operation(
        "example",
        "ReadColors",
        "read_colors",
        output_shape(
            "aws_sdk_example::Output",
            "read_colors",
            vec![
                field(8101, "UpperColor", "upper_color", upper.clone(), false),
                field(8102, "LowerColor", "lower_color", lower.clone(), false),
            ],
        ),
    );
    let service = service_model(
        "example",
        "example",
        operation.clone(),
        vec![
            leaf("Color", "long", upper.sdk_type.as_str(), vec![]),
            leaf("color", "long", lower.sdk_type.as_str(), vec![]),
        ],
    );

    let operation_source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut source, (_, generated)| {
            source.push_str(generated);
            source
        });

    assert!(helper_source.contains("pub(crate) fn convert_shape_0000("));
    assert!(helper_source.contains("pub(crate) fn convert_shape_0001("));
    assert!(
        operation_source
            .contains("super::shared::output_shapes_000::convert_shape_0000(member, 0)")
    );
    assert!(
        operation_source
            .contains("super::shared::output_shapes_000::convert_shape_0001(member, 0)")
    );
    Ok(())
}
fn dynamodb_shapes() -> Vec<ShapeModel> {
    let string = reference("String", "string", "String");
    let blob = reference("Blob", "blob", "aws_smithy_types::Blob");
    let attribute = reference(
        "AttributeValue",
        "union",
        "aws_sdk_dynamodb::types::AttributeValue",
    );
    vec![
        leaf("String", "string", "String", vec![]),
        leaf("Blob", "blob", "aws_smithy_types::Blob", vec![]),
        shape(
            "AttributeValue",
            "union",
            attribute.sdk_type.as_str(),
            vec![
                union_field(
                    field(2001, "S", "s", string.clone(), false),
                    "S",
                    Some("String"),
                ),
                union_field(field(2002, "N", "n", string, false), "N", Some("String")),
                union_field(
                    field(2003, "B", "b", blob, false),
                    "B",
                    Some("aws_sdk_dynamodb::primitives::Blob"),
                ),
            ],
            None,
            None,
            None,
            vec![],
        ),
        shape(
            "Item",
            "map",
            "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>",
            vec![],
            None,
            Some(reference("String", "string", "String")),
            Some(attribute),
            vec![],
        ),
    ]
}
#[test]
fn emits_dynamodb_map_union_and_blob_conversion() -> Result<(), CodegenError> {
    let fields = vec![field(
        2103,
        "Item",
        "item",
        reference(
            "Item",
            "map",
            "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>",
        ),
        false,
    )];
    let sdk_output = output_shape(
        "aws_sdk_dynamodb::operation::get_item::GetItemOutput",
        "get_item",
        fields,
    );
    let operation = operation("dynamodb", "GetItem", "get_item", sdk_output);
    let service = service_model("dynamodb", "dynamodb", operation.clone(), dynamodb_shapes());
    let source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut source, (_, generated)| {
            source.push_str(generated);
            source
        });
    assert!(
        helper_source.contains("inventory_core::record::Value::Bytes(value.as_ref().to_vec())")
    );
    assert!(helper_source.contains("inventory_core::record::Key::Name(key.clone())"));
    assert!(helper_source.contains("aws_sdk_dynamodb::types::AttributeValue::S(member)"));
    assert!(helper_source.contains("FieldId::new(2002)"));
    assert!(source.contains("super::shared::output_shapes_000::convert_shape_0002(member, 0, exclusions, excluded_fields)"));
    Ok(())
}

fn s3_object_shapes() -> Vec<ShapeModel> {
    let string = reference("String", "string", "String");
    let timestamp = reference("LastModified", "timestamp", "aws_smithy_types::DateTime");
    let object = reference("Object", "structure", "aws_sdk_s3::types::Object");
    let objects = reference("ObjectList", "list", "Vec<aws_sdk_s3::types::Object>");
    vec![
        leaf("String", "string", "String", vec![]),
        leaf(
            "LastModified",
            "timestamp",
            "aws_smithy_types::DateTime",
            vec![],
        ),
        structure(
            "Object",
            object.sdk_type.as_str(),
            vec![
                field(3001, "Key", "key", string, false),
                field(3002, "LastModified", "last_modified", timestamp, false),
            ],
        ),
        list("ObjectList", objects.sdk_type.as_str(), object),
    ]
}

#[test]
fn emits_s3_nested_timestamp_conversion() -> Result<(), CodegenError> {
    let sdk_output = output_shape(
        "aws_sdk_s3::operation::list_objects_v2::ListObjectsV2Output",
        "list_objects_v2",
        vec![field(
            3101,
            "Contents",
            "contents",
            reference("ObjectList", "list", "Vec<aws_sdk_s3::types::Object>"),
            false,
        )],
    );
    let operation = operation("s3", "ListObjectsV2", "list_objects_v2", sdk_output);
    let service = service_model("s3", "s3", operation.clone(), s3_object_shapes());
    let source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut source, (_, generated)| {
            source.push_str(generated);
            source
        });
    assert!(helper_source.contains("Time::new(value.secs(), value.subsec_nanos())"));
    assert!(source.contains("if let Some(member) = output.contents.as_ref().filter"));
    assert!(helper_source.contains("FieldId::new(3002)"));
    assert!(source.contains("super::shared::output_shapes_000::convert_shape_0002(member, 0, exclusions, excluded_fields)"));
    Ok(())
}

#[test]
fn groups_service_helpers_into_bounded_modules() -> Result<(), CodegenError> {
    let names = (0..90)
        .map(|index| format!("Output{index:02}"))
        .collect::<Vec<_>>();
    let number = reference("ValueLong", "long", "i64");
    let shapes = std::iter::once(leaf("ValueLong", "long", "i64", vec![]))
        .chain(names.iter().map(|name| {
            structure(
                name,
                &format!("aws_sdk_example::types::{name}"),
                vec![field(5001, "Value", "value", number.clone(), true)],
            )
        }))
        .collect();
    let fields = names
        .iter()
        .map(|name| {
            field(
                5000,
                name,
                &name.to_ascii_lowercase(),
                reference(
                    name,
                    "structure",
                    &format!("aws_sdk_example::types::{name}"),
                ),
                false,
            )
        })
        .collect();
    let operation = operation(
        "example",
        "ListOutputs",
        "list_outputs",
        output_shape("aws_sdk_example::Output", "list_outputs", fields),
    );
    let service = service_model("example", "example", operation.clone(), shapes);

    let helpers = emit_service_output_helpers(&service)?;

    assert_eq!(
        helpers
            .iter()
            .map(|(module, _)| module.as_str())
            .collect::<Vec<_>>(),
        vec!["output_shapes_000", "output_shapes_001"]
    );
    assert!(
        helpers
            .iter()
            .all(|(_, source)| source.lines().count() < 1000)
    );
    assert!(helpers.first().is_some_and(|(_, source)| {
        source.contains("super::output_shapes_001::convert_shape_0090(member, next_depth)")
    }));
    Ok(())
}

#[test]
fn emits_recursive_shape_helpers_with_runtime_depth_limits() -> Result<(), CodegenError> {
    let node = reference("Node", "structure", "aws_sdk_example::types::Node");
    let operation = operation(
        "example",
        "DescribeNode",
        "describe_node",
        output_shape(
            "aws_sdk_example::DescribeNodeOutput",
            "describe_node",
            vec![field(6001, "Node", "node", node.clone(), false)],
        ),
    );
    let node_shape = shape(
        "Node",
        "structure",
        "aws_sdk_example::types::Node",
        vec![field(6002, "Child", "child", node, false)],
        None,
        None,
        None,
        vec![],
    );
    let service = service_model("example", "example", operation.clone(), vec![node_shape]);

    let source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;

    assert!(source.contains("super::shared::output_shapes_000::convert_shape_0000(member, 0, exclusions, excluded_fields)"));
    assert!(helpers.first().is_some_and(|(_, generated)| {
        generated.contains("depth: usize")
            && generated.contains("depth > inventory_core::record::MAX_DEPTH")
            && generated
                .contains("super::output_shapes_000::convert_shape_0000(member, next_depth, exclusions, excluded_fields)")
    }));
    Ok(())
}
#[test]
fn oversized_structures_are_chunked_without_losing_fields_or_exclusions()
-> Result<(), Box<dyn std::error::Error>> {
    let members = (0..180)
        .map(|index| {
            let name = format!("field_{index:03}");
            non_optional_field(
                index + 1,
                &name,
                &name,
                reference("String", "string", "String"),
                false,
            )
        })
        .collect();
    let capabilities = reference(
        "Capabilities",
        "structure",
        "aws_sdk_example::types::Capabilities",
    );
    let mut operation = operation(
        "example",
        "ReadCapabilities",
        "read_capabilities",
        output_shape(
            "aws_sdk_example::Output",
            "read_capabilities",
            vec![non_optional_field(
                9000,
                "Capabilities",
                "capabilities",
                capabilities,
                false,
            )],
        ),
    );
    operation.excluded_fields = vec![90];
    let service = service_model(
        "example",
        "example",
        operation.clone(),
        vec![
            leaf("String", "string", "String", vec![]),
            structure(
                "Capabilities",
                "aws_sdk_example::types::Capabilities",
                members,
            ),
        ],
    );
    let helpers = emit_service_output_helpers(&service)?;
    let operation_source = emit_output_conversion(&service, &operation)?;
    assert!(
        helpers
            .iter()
            .all(|(_, source)| source.lines().count() <= 850)
    );
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut result, (_, source)| {
            result.push_str(source);
            result
        });
    assert!(helper_source.contains("value.field_000"));
    assert!(helper_source.contains("value.field_179"));
    assert!(operation_source.contains("let excluded_fields: &[u32] = &[90];"));
    compile_chunked_structure_fixture(&helpers, &operation_source)?;
    Ok(())
}

#[test]
fn rejects_shapes_the_inventory_record_cannot_represent() {
    let unsupported = reference("Unsupported", "set", "Vec<String>");
    let operation = operation(
        "ec2",
        "DescribeInstances",
        "describe_instances",
        output_shape(
            "aws_sdk_ec2::operation::describe_instances::DescribeInstancesOutput",
            "describe_instances",
            vec![field(1, "Unsupported", "unsupported", unsupported, false)],
        ),
    );
    let service = service_model(
        "ec2",
        "ec2",
        operation.clone(),
        vec![shape(
            "Unsupported",
            "set",
            "Vec<String>",
            vec![],
            Some(reference("String", "string", "String")),
            None,
            None,
            vec![],
        )],
    );

    assert!(matches!(
        emit_output_conversion(&service, &operation),
        Err(CodegenError::UnsupportedShape { .. })
    ));
}

const EMITTED_FIXTURE_PRELUDE: &str = r#"
extern crate self as inventory_core;
extern crate self as inventory_sdk_runtime;
extern crate self as aws_sdk_example;
pub mod record {
    use std::collections::BTreeMap;
    pub const MAX_DEPTH: usize = 32;
    #[derive(Clone, Debug, Ord, PartialOrd, Eq, PartialEq)]
    pub enum Key { Field(FieldId), Name(String) }
    #[derive(Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq)]
    pub struct FieldId(pub u32);
    impl FieldId {
        pub fn new(value: u32) -> Result<Self, ()> { Ok(Self(value)) }
        pub fn value(&self) -> u32 { self.0 }
    }
    #[derive(Clone, Copy)]
    pub struct MemberExclusions;
    impl MemberExclusions {
        pub fn contains(self, _: FieldId) -> bool { false }
    }
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum Value {
        Null,
        Text(String),
        Map(BTreeMap<Key, Value>),
        List(Vec<Value>),
    }
    #[derive(Debug, Eq, PartialEq)]
    pub struct Record(pub Value);
    impl Record {
        pub fn encode(value: &Value) -> Result<Self, ()> { Ok(Self(value.clone())) }
    }
}
pub struct SdkServiceError;
impl SdkServiceError {
    pub fn invalid_input<T>(_: T) -> Self { Self }
    pub fn from_record_error<T>(_: T) -> Self { Self }
}
pub mod types {
    #[derive(Hash, Eq, PartialEq)]
    pub enum Mode { Fast }
    impl Mode {
        pub fn as_str(&self) -> &'static str { "FAST" }
    }
    pub struct Node { pub child: Option<Box<Node>> }
}
pub struct Output {
    pub items: Option<Vec<Vec<Option<String>>>>,
    pub entries: Option<std::collections::HashMap<String, Option<String>>>,
    pub enum_entries: Option<std::collections::HashMap<types::Mode, String>>,
    pub root: Option<Box<types::Node>>,
}
mod service {
    use super::*;
    mod shared {
"#;

#[test]
fn sparse_collections_enum_keys_and_boxed_recursion_compile_through_shared_modules()
-> Result<(), Box<dyn std::error::Error>> {
    let (service, operation) = sparse_output_service();
    let operation_source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut result, (_, source)| {
            result.push_str(source);
            result
        });

    assert!(helper_source.contains("pub(crate) fn convert_shape_0002(value: &[Option<String>]"));
    assert!(helper_source.contains("pub(crate) fn convert_shape_0005(value: &str"));
    assert!(helper_source.contains("None => Ok(inventory_core::record::Value::Null)"));
    assert!(helper_source.contains("None => inventory_core::record::Value::Null"));
    assert!(helper_source.contains("Key::Name(key.as_str().to_owned())"));
    assert!(
        operation_source.contains("convert_shape_0003(member, 0, exclusions, excluded_fields)")
    );
    assert!(helper_source.contains("if let Some(member) = value.child.as_ref().filter"));

    compile_nested_helpers_fixture(&helpers, &operation_source)?;
    Ok(())
}

fn sparse_output_service() -> (ServiceModel, OperationModel) {
    let operation = sparse_output_operation();
    let service = service_model("example", "example", operation.clone(), sparse_shapes());
    (service, operation)
}

fn sparse_shapes() -> Vec<ShapeModel> {
    let string = reference("String", "string", "String");
    let mode = reference("Mode", "enum", "aws_sdk_example::types::Mode");
    let node = reference("Node", "structure", "aws_sdk_example::types::Node");
    let items = reference("Items", "list", "Vec<Option<String>>");
    let rows = reference("Rows", "list", "Vec<Vec<Option<String>>>");
    let entries = reference(
        "Entries",
        "map",
        "std::collections::HashMap<String, Option<String>>",
    );
    let enum_entries = reference(
        "EnumEntries",
        "map",
        "std::collections::HashMap<aws_sdk_example::types::Mode, String>",
    );
    let mut child = field(7004, "Child", "child", node.clone(), false);
    child.sdk_field_optional = true;
    child.sdk_storage_type = "Option<Box<aws_sdk_example::types::Node>>".to_owned();
    vec![
        leaf("String", "string", "String", vec![]),
        leaf("Mode", "enum", &mode.sdk_type, vec!["FAST".to_owned()]),
        list("Items", items.sdk_type.as_str(), string.clone()),
        list("Rows", rows.sdk_type.as_str(), items),
        shape(
            "Entries",
            "map",
            &entries.sdk_type,
            vec![],
            None,
            Some(string.clone()),
            Some(string.clone()),
            vec![],
        ),
        shape(
            "EnumEntries",
            "map",
            &enum_entries.sdk_type,
            vec![],
            None,
            Some(mode),
            Some(string),
            vec![],
        ),
        structure("Node", node.sdk_type.as_str(), vec![child]),
    ]
}

fn sparse_output_operation() -> OperationModel {
    let rows = reference("Rows", "list", "Vec<Vec<Option<String>>>");
    let entries = reference(
        "Entries",
        "map",
        "std::collections::HashMap<String, Option<String>>",
    );
    let enum_entries = reference(
        "EnumEntries",
        "map",
        "std::collections::HashMap<aws_sdk_example::types::Mode, String>",
    );
    let node = reference("Node", "structure", "aws_sdk_example::types::Node");
    let mut item_field = field(7001, "Rows", "items", rows, false);
    item_field.sdk_field_optional = true;
    let mut entries_field = field(7002, "Entries", "entries", entries, false);
    entries_field.sdk_field_optional = true;
    let mut enum_field = field(7005, "EnumEntries", "enum_entries", enum_entries, false);
    enum_field.sdk_field_optional = true;
    let mut root_field = field(7003, "Root", "root", node, false);
    root_field.sdk_field_optional = true;
    operation(
        "example",
        "ReadValues",
        "read_values",
        output_shape(
            "aws_sdk_example::Output",
            "read_values",
            vec![item_field, entries_field, enum_field, root_field],
        ),
    )
}

fn compile_nested_helpers_fixture(
    helpers: &[(String, String)],
    operation: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;

    let mut fixture = String::from(EMITTED_FIXTURE_PRELUDE);
    helpers.iter().try_for_each(|(module, source)| {
        writeln!(fixture, "pub(super) mod {module} {{")?;
        fixture.push_str(source);
        writeln!(fixture, "}}")?;
        Ok::<(), std::fmt::Error>(())
    })?;
    fixture.push_str("}\nmod operation {\n");
    fixture.push_str(operation);
    fixture.push_str("}\npub(crate) fn convert(output: &Output) -> Result<record::Record, SdkServiceError> { operation::convert_read_values(output, &record::MemberExclusions) }\n}\n");
    fixture.push_str(
        "#[test]\nfn sparse_nulls_and_absent_members_remain_distinct() {\n\
         let output = Output {\n\
         items: Some(vec![vec![Some(\"present\".to_owned()), None]]),\n\
         entries: Some(std::collections::HashMap::from([(\"missing\".to_owned(), None)])),\n\
         enum_entries: Some(std::collections::HashMap::from([(types::Mode::Fast, \"mapped\".to_owned())])),\n\
         root: Some(Box::new(types::Node { child: None })),\n\
     };\n\
     let converted = service::convert(&output);\n\
     assert!(converted.is_ok());\n\
     if let Ok(record) = converted {\n\
         let expected = record::Value::Map(std::collections::BTreeMap::from([\n\
             (record::Key::Field(record::FieldId(7001)), record::Value::List(vec![record::Value::List(vec![record::Value::Text(\"present\".to_owned()), record::Value::Null])])),\n\
             (record::Key::Field(record::FieldId(7002)), record::Value::Map(std::collections::BTreeMap::from([(record::Key::Name(\"missing\".to_owned()), record::Value::Null)]))),\n\
             (record::Key::Field(record::FieldId(7005)), record::Value::Map(std::collections::BTreeMap::from([(record::Key::Name(\"FAST\".to_owned()), record::Value::Text(\"mapped\".to_owned()))]))),\n\
             (record::Key::Field(record::FieldId(7003)), record::Value::Map(std::collections::BTreeMap::new())),\n\
         ]));\n\
             assert_eq!(record.0, expected);\n\
         }\n\
         }\n",
    );
    compile_rust_fixture(fixture)
}
fn compile_chunked_structure_fixture(
    helpers: &[(String, String)],
    operation: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;
    let declarations = (0..180)
        .map(|index| format!("pub field_{index:03}: String,"))
        .collect::<Vec<_>>()
        .join("\n");
    let values = (0..180)
        .map(|index| {
            let value = match index {
                0 => "first",
                179 => "last",
                _ => "member",
            };
            format!("field_{index:03}: {value:?}.to_owned(),")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut fixture = EMITTED_FIXTURE_PRELUDE
        .replace(
            "    pub struct Node {",
            &format!("    pub struct Capabilities {{ {declarations} }}\n    pub struct Node {{"),
        )
        .replace(
            "    pub root: Option<Box<types::Node>>,\n",
            "    pub root: Option<Box<types::Node>>,\n    pub capabilities: types::Capabilities,\n",
        );
    helpers.iter().try_for_each(|(module, source)| {
        writeln!(fixture, "pub(super) mod {module} {{")?;
        fixture.push_str(source);
        writeln!(fixture, "}}")?;
        Ok::<(), std::fmt::Error>(())
    })?;
    fixture.push_str("}\nmod operation {\n");
    fixture.push_str(operation);
    fixture.push_str("}\npub(crate) fn convert(output: &Output) -> Result<record::Record, SdkServiceError> { operation::convert_read_capabilities(output, &record::MemberExclusions) }\n}\n");
    fixture.push_str(&format!(
        "#[test]\nfn oversized_structure_preserves_members_and_exclusions() {{\nlet output = Output {{ items: None, entries: None, enum_entries: None, root: None, capabilities: types::Capabilities {{ {values} }} }};\nlet valid = match service::convert(&output) {{ Ok(record) => match record.0 {{ record::Value::Map(output) => match output.get(&record::Key::Field(record::FieldId(9000))) {{ Some(record::Value::Map(fields)) => fields.get(&record::Key::Field(record::FieldId(1))) == Some(&record::Value::Text(\"first\".to_owned())) && fields.get(&record::Key::Field(record::FieldId(180))) == Some(&record::Value::Text(\"last\".to_owned())) && !fields.contains_key(&record::Key::Field(record::FieldId(90))), _ => false }}, _ => false }}, Err(_) => false }};\nassert!(valid);\n}}\n"
    ));
    compile_rust_fixture(fixture)
}

#[test]
fn only_flat_sorted_optional_text_without_wire_presence_uses_borrowed_encoding()
-> Result<(), CodegenError> {
    let text = reference("Text", "string", "String");
    let fields = vec![
        field(1, "Name", "name", text.clone(), false),
        field(2, "Arn", "arn", text, false),
    ];
    let mut op = operation(
        "example",
        "Get",
        "get",
        output_shape("Output", "get", fields),
    );
    op.excluded_fields = vec![2];
    let service = service_model("example", "example", op.clone(), vec![]);
    let source = emit_output_conversion(&service, &op)?;
    assert!(source.contains("Record::encode_text_fields"));
    assert!(source.contains("output.name.as_deref()"));
    assert!(source.contains("!exclusions.contains(id) && !excluded_fields.contains(&id.value())"));
    assert!(source.contains("let excluded_fields: &[u32] = &[2];"));
    op.output.fields.reverse();
    assert!(!emit_output_conversion(&service, &op)?.contains("encode_text_fields"));
    op.output.fields.reverse();
    op.snapshot_source_fields.push("Name".to_owned());
    let source = emit_output_conversion(&service, &op)?;
    assert!(!source.contains("encode_text_fields"));
    assert!(source.contains("presence.contains("));
    Ok(())
}
