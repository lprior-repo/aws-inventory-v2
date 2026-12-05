use crate::model::{
    CodegenError, FieldModel, InputShape, OperationModel, OutputShape, ServiceModel, ShapeModel,
    ShapeRef,
};
use crate::outputs::emit_service_output_helpers;

fn operation() -> OperationModel {
    OperationModel {
        service: "example".to_owned(),
        operation: "ReadValue".to_owned(),
        aliases: Vec::new(),
        excluded_fields: Vec::new(),
        deprecated: false,
        sdk_crate: "aws_sdk_example".to_owned(),
        sdk_module: "example".to_owned(),
        method: "read_value".to_owned(),
        input: InputShape {
            operation: "ReadValue".to_owned(),
            method: "read_value".to_owned(),
            sdk_type: "aws_sdk_example::operation::read_value::ReadValueInput".to_owned(),
            fields: Vec::new(),
        },
        output: OutputShape {
            operation: "ReadValue".to_owned(),
            method: "read_value".to_owned(),
            sdk_type: "aws_sdk_example::operation::read_value::ReadValueOutput".to_owned(),
            deprecated: false,
            fields: vec![FieldModel {
                id: 1,
                name: "Value".to_owned(),
                json_name: None,
                xml_name: None,
                http_payload: false,
                sdk_name: None,
                sdk_field_name: "value".to_owned(),
                sdk_field_optional: false,
                sdk_storage_type: "i64".to_owned(),
                sdk_variant_name: None,
                sdk_variant_payload_type: None,
                shape: ShapeRef {
                    name: "ActiveValue".to_owned(),
                    kind: "long".to_owned(),
                    sdk_type: "i64".to_owned(),
                    streaming: false,
                },
                required: false,
                deprecated: false,
                setter_deprecated: false,
            }],
        },
        snapshot_wire_fields: Vec::new(),
        snapshot_source_fields: Vec::new(),
        completion_flag_field: None,
        completion_wire_field: None,
        wire_protocol: None,
    }
}

fn service_with_unreferenced_shape() -> ServiceModel {
    ServiceModel {
        catalog_name: "example".to_owned(),
        sdk_package: "aws-sdk-example".to_owned(),
        sdk_crate: "aws_sdk_example".to_owned(),
        sdk_version: None,
        sdk_module: "example".to_owned(),
        model_path: std::path::PathBuf::new(),
        operations: vec![operation()],
        shapes: vec![
            ShapeModel {
                name: "ActiveValue".to_owned(),
                kind: "long".to_owned(),
                sdk_type: "i64".to_owned(),
                members: Vec::new(),
                member: None,
                key: None,
                value: None,
                streaming: false,
                enum_values: Vec::new(),
                build_fallible: false,
                deprecated: false,
            },
            ShapeModel {
                name: "UnreferencedValue".to_owned(),
                kind: "structure".to_owned(),
                sdk_type: "aws_sdk_example::types::UnreferencedValue".to_owned(),
                members: Vec::new(),
                member: None,
                key: None,
                value: None,
                streaming: false,
                enum_values: Vec::new(),
                build_fallible: false,
                deprecated: false,
            },
        ],
    }
}

#[test]
fn unreferenced_shape_has_no_emitted_converter() -> Result<(), CodegenError> {
    // Given a service model with an operation root and an unused registry shape.
    let service = service_with_unreferenced_shape();
    // When its output helper source is generated.
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .map(|(_, source)| source.as_str())
        .collect::<String>();
    // Then only the operation-reachable converter is present.
    assert_eq!(
        helper_source
            .matches("pub(crate) fn convert_shape_")
            .count(),
        1
    );
    assert!(helper_source.contains("convert_shape_0000"));
    Ok(())
}
