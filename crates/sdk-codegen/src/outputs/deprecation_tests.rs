use super::*;

#[test]
fn deprecated_operation_does_not_mark_output_converter_without_deprecated_accessors()
-> Result<(), CodegenError> {
    let value = reference("Value", "string", "String");
    let output = output_shape(
        "aws_sdk_example::types::LegacyOutput",
        "legacy",
        vec![field(1, "value", "value", value, false)],
    );
    let mut operation = operation("example", "Legacy", "legacy", output);
    operation.deprecated = true;
    let service = service_model("example", "example", operation.clone(), vec![]);

    let source = emit_output_conversion(&service, &operation)?;
    assert!(source.contains("pub(super) fn convert_legacy"));
    assert!(!source.starts_with("#[expect(deprecated"));
    Ok(())
}
#[test]
fn deprecated_output_type_marks_only_converters_that_name_it() -> Result<(), CodegenError> {
    let mut output = output_shape(
        "aws_sdk_example::types::LegacyOutput",
        "legacy",
        vec![field(
            1,
            "value",
            "value",
            reference("Value", "string", "String"),
            false,
        )],
    );
    output.deprecated = true;
    let operation = operation("example", "Legacy", "legacy", output);
    let service = service_model("example", "example", operation.clone(), vec![]);
    let source = emit_output_conversion(&service, &operation)?;
    assert!(source.starts_with("#[expect(deprecated"));
    Ok(())
}

#[test]
fn empty_output_converter_does_not_name_deprecated_output_type() -> Result<(), CodegenError> {
    let mut output = output_shape("aws_sdk_example::types::LegacyOutput", "legacy", vec![]);
    output.deprecated = true;
    let operation = operation("example", "Legacy", "legacy", output);
    let service = service_model("example", "example", operation.clone(), vec![]);
    let source = emit_output_conversion(&service, &operation)?;
    assert!(source.contains("fn convert_legacy()"));
    assert!(!source.starts_with("#[expect(deprecated"));
    Ok(())
}

#[test]
fn emits_unit_union_variants_without_payloads() -> Result<(), CodegenError> {
    let unit = reference("Unit", "unit", "()");
    let choice = reference("Choice", "union", "aws_sdk_example::types::Choice");
    let operation = operation(
        "example",
        "GetChoice",
        "get_choice",
        output_shape(
            "aws_sdk_example::GetChoiceOutput",
            "get_choice",
            vec![field(7101, "Choice", "choice", choice.clone(), false)],
        ),
    );
    let variants = std::iter::once(union_field(
        field(7102, "Empty", "empty", unit.clone(), false),
        "Empty",
        None,
    ))
    .chain((1..90).map(|index| {
        let variant = format!("Variant{index:03}");
        union_field(
            field(7102 + index, &variant, &variant, unit.clone(), false),
            &variant,
            Some("()"),
        )
    }))
    .collect();
    let union = shape(
        "Choice",
        "union",
        choice.sdk_type.as_str(),
        variants,
        None,
        None,
        None,
        vec![],
    );
    let service = service_model(
        "example",
        "example",
        operation.clone(),
        vec![leaf("Unit", "unit", "()", vec![]), union],
    );
    let source = emit_output_conversion(&service, &operation)?;
    let helpers = emit_service_output_helpers(&service)?;
    let helper_source = helpers
        .iter()
        .fold(String::new(), |mut source, (_, generated)| {
            source.push_str(generated);
            source
        });
    assert!(source.contains(
        "super::shared::output_shapes_000::convert_shape_0000(member, 0, exclusions, excluded_fields)"
    ));
    assert!(helper_source.contains("aws_sdk_example::types::Choice::Empty =>"));
    assert!(helper_source.contains("convert_shape_0001(&member, next_depth)"));
    assert!(helper_source.contains("Ok(inventory_core::record::Value::Null)"));
    assert!(helper_source.contains("convert_shape_0001(_value: &(), depth: usize)"));
    assert!(!helper_source.contains("drop(value)"));
    assert!(
        helpers
            .iter()
            .all(|(_, source)| source.lines().count() <= 850)
    );
    assert!(helper_source.contains("Variant001"));
    assert!(helper_source.contains("Variant089"));
    Ok(())
}
