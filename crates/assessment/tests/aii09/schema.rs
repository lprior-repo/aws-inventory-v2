use super::{
    RESOURCE_TYPE, URN, check_equal, check_true, export_bytes, omitted_empty_resources_export,
    parse_resource_fields, resource_count_field, resource_object, valid_export, valid_v4_export,
};
use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreviewError, DeclaredConfigPreviewInput, DeclaredPropertyValue, DeclaredValue,
    preview_declared_configurations,
};
use inventory_assessment::iac::pulumi_export::{PulumiError, PulumiUrn, parse_pulumi_export};
use serde_json::{Value, json};

#[test]
fn init_errors_refuse_parse_and_preview_then_recover() -> Result<(), String> {
    const COMPONENT_URN: &str = "urn:pulumi:dev::proj::Group::component";
    let export_bytes_for = |init_errors: Option<Value>| {
        let mut fields = vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "accepted"})),
        ];
        if let Some(errors) = init_errors {
            fields.push(("initErrors", errors));
        }
        export_bytes(vec![resource_object(COMPONENT_URN, "Group", fields)])
    };
    let valid = export_bytes_for(Some(json!([])));
    let parsed = parse_pulumi_export(&valid).map_err(|error| error.to_string())?;
    check_equal(parsed.resources().len(), 1)?;
    check_equal(
        parsed
            .by_urn(COMPONENT_URN)
            .map(|resource| resource.resource_type()),
        Some("Group"),
    )?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid))
        .map_err(|error| error.to_string())?;
    check_equal(previews.len(), 1)?;
    check_true(
        matches!(
            previews.first().and_then(|preview| preview.configuration().property("value").ok()),
            Some(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "accepted"
        ),
        "valid export preview lost its resource input",
    )?;

    let incomplete = export_bytes_for(Some(json!(["create failed"])));
    check_equal(
        parse_pulumi_export(&incomplete),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&incomplete)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::IncompleteExport,
        )),
    )?;

    let recovered = export_bytes_for(None);
    let recovered_export = parse_pulumi_export(&recovered).map_err(|error| error.to_string())?;
    check_equal(recovered_export.resources().len(), 1)?;
    check_equal(
        recovered_export
            .by_urn(COMPONENT_URN)
            .map(|resource| resource.resource_type()),
        Some("Group"),
    )?;
    let recovered_previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&recovered))
            .map_err(|error| error.to_string())?;
    check_equal(recovered_previews.len(), 1)?;
    check_true(
        matches!(
            recovered_previews.first().and_then(|preview| preview.configuration().property("value").ok()),
            Some(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "accepted"
        ),
        "valid export preview did not recover after initErrors rejection",
    )
}

fn check_qualified_urn_roundtrip(
    bytes: &[u8],
    expected: &[(&str, &str, &str)],
) -> Result<(), String> {
    let export = parse_pulumi_export(bytes).map_err(|error| error.to_string())?;
    check_equal(export.resources().len(), expected.len())?;
    for (urn, resource_type, _) in expected {
        let resource = export.by_urn(urn).ok_or("missing qualified resource")?;
        let parsed =
            PulumiUrn::from_exported_key(urn, resource).map_err(|error| error.to_string())?;
        check_equal(parsed.key(), *urn)?;
        check_equal(
            (resource.urn().key(), resource.resource_type()),
            (*urn, *resource_type),
        )?;
    }

    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes))
        .map_err(|error| error.to_string())?;
    check_equal(
        previews
            .iter()
            .map(|preview| preview.declaration_id())
            .collect::<Vec<_>>(),
        expected.iter().map(|(urn, _, _)| *urn).collect::<Vec<_>>(),
    )?;
    for preview in &previews {
        let (_, _, value) = expected
            .iter()
            .find(|(urn, _, _)| *urn == preview.declaration_id())
            .copied()
            .ok_or("qualified preview has no expected input")?;
        check_true(
            matches!(
                preview.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(actual))) if actual == value
            ),
            "qualified preview did not preserve its resource input",
        )?;
    }
    Ok(())
}

fn qualified_urn_fixture() -> (Vec<u8>, [(&'static str, &'static str, &'static str); 5]) {
    const COMPONENT: &str = "Group:sub:part:Alias";
    const EMPTY_MODULE: &str = "aws::BucketObject";
    const EMPTY_MODULE_URN: &str = "urn:pulumi:dev::proj::aws::BucketObject::empty-module";
    const PARENT_TYPE: &str = "parent:mod:Component";
    const COMPONENT_URN: &str = "urn:pulumi:dev::proj::Group:sub:part:Alias::component";
    const PARENT_URN: &str = "urn:pulumi:dev::proj::parent:mod:Component::parent";
    const NESTED_URN: &str =
        "urn:pulumi:dev::proj::parent:mod:Component$aws:s3/bucket:Bucket::nested";
    let expected = [
        (URN, RESOURCE_TYPE, "provider-resource"),
        (EMPTY_MODULE_URN, EMPTY_MODULE, "empty-module"),
        (COMPONENT_URN, COMPONENT, "qualified-component"),
        (PARENT_URN, PARENT_TYPE, "nested-parent"),
        (NESTED_URN, RESOURCE_TYPE, "nested-resource"),
    ];
    let bytes = export_bytes(vec![
        resource_object(
            URN,
            RESOURCE_TYPE,
            vec![
                ("custom", json!(true)),
                ("inputs", json!({"value": "provider-resource"})),
            ],
        ),
        resource_object(
            EMPTY_MODULE_URN,
            EMPTY_MODULE,
            vec![
                ("custom", json!(true)),
                ("inputs", json!({"value": "empty-module"})),
            ],
        ),
        resource_object(
            COMPONENT_URN,
            COMPONENT,
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "qualified-component"})),
            ],
        ),
        resource_object(
            PARENT_URN,
            PARENT_TYPE,
            vec![
                ("custom", json!(true)),
                ("inputs", json!({"value": "nested-parent"})),
            ],
        ),
        resource_object(
            NESTED_URN,
            RESOURCE_TYPE,
            vec![
                ("custom", json!(true)),
                ("parent", json!(PARENT_URN)),
                ("inputs", json!({"value": "nested-resource"})),
            ],
        ),
    ]);
    (bytes, expected)
}

#[test]
fn qualified_urn_forms_roundtrip_through_parser_and_preview() -> Result<(), String> {
    let (valid, expected) = qualified_urn_fixture();
    for (urn, resource_type, _) in &expected {
        if *resource_type == "Group:sub:part:Alias" {
            check_equal(PulumiUrn::parse(urn), Err(PulumiError::InvalidUrn))?;
        } else {
            let parsed = PulumiUrn::parse(urn).map_err(|error| error.to_string())?;
            check_equal(parsed.key(), *urn)?;
        }
    }
    check_qualified_urn_roundtrip(&valid, &expected)
}

#[test]
fn malformed_urn_rejects_after_success_and_recovers_distinctly() -> Result<(), String> {
    const COMPONENT_URN: &str = "urn:pulumi:dev::proj::Group::component";
    const MALFORMED_URN: &str = "urn:pulumi:dev::proj::Group::";
    const RECOVERED_URN: &str = "urn:pulumi:dev::proj::Group::recovered";
    const COMPONENT_TYPE: &str = "Group";
    let valid = export_bytes(vec![resource_object(
        COMPONENT_URN,
        COMPONENT_TYPE,
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "before-malformed"})),
        ],
    )]);
    check_qualified_urn_roundtrip(
        &valid,
        &[(COMPONENT_URN, COMPONENT_TYPE, "before-malformed")],
    )?;

    check_equal(
        PulumiUrn::parse(MALFORMED_URN),
        Err(PulumiError::InvalidUrn),
    )?;
    let malformed = export_bytes(vec![resource_object(
        MALFORMED_URN,
        COMPONENT_TYPE,
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "invalid"})),
        ],
    )]);
    check_equal(
        parse_pulumi_export(&malformed),
        Err(PulumiError::InvalidUrn),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&malformed)),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidUrn)),
    )?;

    let recovered = export_bytes(vec![resource_object(
        RECOVERED_URN,
        COMPONENT_TYPE,
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "different-recovery"})),
        ],
    )]);
    check_qualified_urn_roundtrip(
        &recovered,
        &[(RECOVERED_URN, COMPONENT_TYPE, "different-recovery")],
    )
}

#[test]
fn component_dependency_type_resolves_from_export_rows() -> Result<(), String> {
    const COMPONENT_URN: &str = "urn:pulumi:dev::proj::Group:sub:part:Alias::component";
    const CHILD_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::child";
    let component = resource_object(
        COMPONENT_URN,
        "Group:sub:part:Alias",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "component"})),
        ],
    );

    for (dependency_field, dependency_value) in [
        ("dependencies", json!([COMPONENT_URN])),
        ("propertyDependencies", json!({"value": [COMPONENT_URN]})),
    ] {
        let child = resource_object(
            CHILD_URN,
            RESOURCE_TYPE,
            vec![
                ("custom", json!(true)),
                (dependency_field, dependency_value),
                ("inputs", json!({"value": "child"})),
            ],
        );
        for (rows, expected_order) in [
            (
                vec![component.clone(), child.clone()],
                [COMPONENT_URN, CHILD_URN],
            ),
            (
                vec![child.clone(), component.clone()],
                [CHILD_URN, COMPONENT_URN],
            ),
        ] {
            let bytes = export_bytes(rows);
            let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
            check_equal(export.resources().len(), 2)?;
            check_equal(
                export
                    .by_urn(COMPONENT_URN)
                    .map(|resource| (resource.urn().key(), resource.resource_type())),
                Some((COMPONENT_URN, "Group:sub:part:Alias")),
            )?;
            check_equal(
                export
                    .declarations()
                    .map(|resource| resource.urn().key())
                    .collect::<Vec<_>>(),
                expected_order.to_vec(),
            )?;

            let previews =
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
                    .map_err(|error| error.to_string())?;
            check_equal(
                previews
                    .iter()
                    .map(|preview| preview.declaration_id())
                    .collect::<Vec<_>>(),
                expected_order.to_vec(),
            )?;
            for preview in &previews {
                let expected_value = if preview.declaration_id() == COMPONENT_URN {
                    "component"
                } else {
                    "child"
                };
                check_true(
                    matches!(
                        preview.configuration().property("value"),
                        Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                            if value == expected_value
                    ),
                    "dependency-resolved preview paired the wrong input with its resource",
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn unresolved_invalid_and_cross_stack_dependencies_reject() -> Result<(), String> {
    const CHILD_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::child";
    const UNRESOLVED_COMPONENT_URN: &str = "urn:pulumi:dev::proj::Group:sub:part:Alias::missing";
    const CROSS_STACK_URN: &str = "urn:pulumi:other::proj::aws:s3/bucket:Bucket::external";

    for (dependency, expected) in [
        (UNRESOLVED_COMPONENT_URN, PulumiError::InvalidUrn),
        (CROSS_STACK_URN, PulumiError::InconsistentStack),
    ] {
        let bytes = export_bytes(vec![resource_object(
            CHILD_URN,
            RESOURCE_TYPE,
            vec![
                ("custom", json!(true)),
                ("dependencies", json!([dependency])),
                ("inputs", json!({"value": "child"})),
            ],
        )]);
        check_equal(parse_pulumi_export(&bytes), Err(expected))?;
        check_equal(
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes)),
            Err(DeclaredConfigPreviewError::Pulumi(expected)),
        )?;
    }
    Ok(())
}

#[test]
fn late_invalid_inputs_reject_at_the_public_boundary_then_recover() -> Result<(), String> {
    const FIRST_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::first";
    const INVALID_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::invalid";
    const RECOVERED_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::recovered";
    let valid_prefix = resource_object(
        FIRST_URN,
        RESOURCE_TYPE,
        vec![("inputs", json!({"bucket": "before-failure"}))],
    );
    let invalid_late_row =
        resource_object(INVALID_URN, RESOURCE_TYPE, vec![("inputs", json!(true))]);
    let malformed = export_bytes(vec![valid_prefix, invalid_late_row]);

    check_equal(
        parse_pulumi_export(&malformed),
        Err(PulumiError::InvalidResource),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&malformed)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::InvalidResource,
        )),
    )?;

    let recovered = export_bytes(vec![resource_object(
        RECOVERED_URN,
        RESOURCE_TYPE,
        vec![("inputs", json!({"bucket": "after-failure"}))],
    )]);
    let parsed = parse_pulumi_export(&recovered).map_err(|error| error.to_string())?;
    check_equal(
        parsed
            .declarations()
            .map(|row| row.urn().key())
            .collect::<Vec<_>>(),
        vec![RECOVERED_URN],
    )?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&recovered))
        .map_err(|error| error.to_string())?;
    check_equal(
        previews
            .iter()
            .map(|row| row.declaration_id())
            .collect::<Vec<_>>(),
        vec![RECOVERED_URN],
    )?;
    let preview = previews.first().ok_or("missing recovered preview")?;
    check_true(
        matches!(
            preview.configuration().property("bucket"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "after-failure"
        ),
        "recovered preview retained the rejected export's input",
    )
}

#[test]
fn dependency_cycles_reject_in_either_order_while_dags_succeed() -> Result<(), String> {
    const FIRST: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::dag-first";
    const SECOND: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::dag-second";
    const THIRD: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::dag-third";
    let first = resource_object(
        FIRST,
        RESOURCE_TYPE,
        vec![("inputs", json!({"bucket": "first"}))],
    );
    let second = resource_object(
        SECOND,
        RESOURCE_TYPE,
        vec![
            ("dependencies", json!([FIRST])),
            ("inputs", json!({"bucket": "second"})),
        ],
    );
    let third = resource_object(
        THIRD,
        RESOURCE_TYPE,
        vec![
            ("propertyDependencies", json!({"bucket": [SECOND]})),
            ("inputs", json!({"bucket": "third"})),
        ],
    );

    for (rows, expected_order, expected_values) in [
        (
            vec![first.clone(), second.clone(), third.clone()],
            [FIRST, SECOND, THIRD],
            ["first", "second", "third"],
        ),
        (
            vec![third.clone(), second.clone(), first.clone()],
            [THIRD, SECOND, FIRST],
            ["third", "second", "first"],
        ),
    ] {
        let bytes = export_bytes(rows);
        let parsed = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
        check_true(
            parsed
                .declarations()
                .map(|row| row.urn().key())
                .eq(expected_order),
            "valid dependency DAG changed declaration order",
        )?;
        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
            .map_err(|error| error.to_string())?;
        check_true(
            previews
                .iter()
                .map(|row| row.declaration_id())
                .eq(expected_order),
            "valid dependency DAG changed preview order",
        )?;
        for (preview, expected_value) in previews.iter().zip(expected_values) {
            check_true(
                matches!(
                    preview.configuration().property("bucket"),
                    Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                        if value == expected_value
                ),
                "valid dependency DAG paired inputs with the wrong resource",
            )?;
        }
    }

    let dependency_cycle = [
        resource_object(
            FIRST,
            RESOURCE_TYPE,
            vec![
                ("dependencies", json!([SECOND])),
                ("inputs", json!({"bucket": "cycle-first"})),
            ],
        ),
        resource_object(
            SECOND,
            RESOURCE_TYPE,
            vec![
                ("dependencies", json!([FIRST])),
                ("inputs", json!({"bucket": "cycle-second"})),
            ],
        ),
    ];
    let property_dependency_cycle = [
        resource_object(
            FIRST,
            RESOURCE_TYPE,
            vec![
                ("propertyDependencies", json!({"bucket": [SECOND]})),
                ("inputs", json!({"bucket": "cycle-first"})),
            ],
        ),
        resource_object(
            SECOND,
            RESOURCE_TYPE,
            vec![
                ("propertyDependencies", json!({"bucket": [FIRST]})),
                ("inputs", json!({"bucket": "cycle-second"})),
            ],
        ),
    ];
    for cycle in [dependency_cycle, property_dependency_cycle] {
        for rows in [
            vec![cycle[0].clone(), cycle[1].clone()],
            vec![cycle[1].clone(), cycle[0].clone()],
        ] {
            let bytes = export_bytes(rows);
            check_equal(
                parse_pulumi_export(&bytes),
                Err(PulumiError::InvalidResource),
            )?;
            check_equal(
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes)),
                Err(DeclaredConfigPreviewError::Pulumi(
                    PulumiError::InvalidResource,
                )),
            )?;
        }
    }

    let recovered = export_bytes(vec![resource_object(
        THIRD,
        RESOURCE_TYPE,
        vec![("inputs", json!({"bucket": "recovered-dag"}))],
    )]);
    let parsed = parse_pulumi_export(&recovered).map_err(|error| error.to_string())?;
    check_equal(
        parsed
            .declarations()
            .map(|row| row.urn().key())
            .collect::<Vec<_>>(),
        vec![THIRD],
    )?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&recovered))
        .map_err(|error| error.to_string())?;
    check_equal(
        previews
            .iter()
            .map(|row| row.declaration_id())
            .collect::<Vec<_>>(),
        vec![THIRD],
    )?;
    check_true(
        matches!(
            previews.first().and_then(|row| row.configuration().property("bucket").ok()),
            Some(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "recovered-dag"
        ),
        "recovered DAG preview retained a cyclic input",
    )
}

#[test]
fn schema_and_field_adjacent_invalid_values_reject() -> Result<(), String> {
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":{}}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":null}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"manifest":{"time":[],"magic":"","version":"v3.0.0"}}}"#,
        ),
        Err(PulumiError::MalformedExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":"none"}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":[]}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":null}"#).map(|export| {
            (
                export.stack().map(|stack| stack.as_str().to_owned()),
                export.resources().len(),
            )
        }),
        Ok((None, 0)),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"metadata":[]}}"#),
        Err(PulumiError::MalformedExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"manifest":{"time":[],"magic":"","version":"v3.0.0"}}}"#,
        ),
        Err(PulumiError::MalformedExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"resources":null}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"resources":{}}}"#),
        Err(PulumiError::MissingResources),
    )?;
    for bytes in [
        br#"{"version":3,"deployment":{"resources":[7],"resources":[]}}"#.as_slice(),
        br#"{"version":3,"version":3,"deployment":{"manifest":{}}}"#.as_slice(),
        br#"{"version":3,"deployment":{"manifest":{},"manifest":{},"resources":[]}}"#.as_slice(),
        br#"{"version":3,"deployment":{"manifest":{"metadata":{"x":1,"x":2}}}}"#.as_slice(),
    ] {
        check_equal(parse_pulumi_export(bytes), Err(PulumiError::DuplicateField))?;
    }
    check_equal(
        parse_pulumi_export(omitted_empty_resources_export())
            .map(|export| export.resources().len()),
        Ok(0),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"resources":[]}}"#)
            .map(|export| export.resources().len()),
        Ok(0),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"pending_operations":[]}}"#)
            .map(|export| export.resources().len()),
        Ok(0),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[],"pending_operations":[{}]}}"#,
        ),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket","pendingReplacement":true,"id":"old"}]}}"#),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket","pendingReplacement":"true"}]}}"#),
        Err(PulumiError::InvalidResource),
    )?;
    check_equal(
        parse_pulumi_export(&vec![b' '; 16 * 1024 * 1024 + 1]),
        Err(PulumiError::ExportTooLarge),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"pending_operations":null}}"#),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"},"pending_operations":[{}]}}"#),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:sns/topic:Topic"}]}}"#),
        Err(PulumiError::InvalidType),
    )?;
    let qualified_urn = "urn:pulumi:dev::proj::parent:mod:Component$aws:s3/bucket:Bucket::child";
    let qualified = parse_resource_fields(qualified_urn, RESOURCE_TYPE, vec![])
        .map_err(|error| error.to_string())?;
    let resource = qualified
        .resources()
        .first()
        .ok_or("missing qualified resource")?;
    check_equal(resource.urn().as_str(), qualified_urn)?;
    check_equal(resource.resource_type(), RESOURCE_TYPE)?;
    check_equal(
        PulumiUrn::parse("").map(|urn| urn.as_str().to_owned()),
        Err(PulumiError::InvalidUrn),
    )?;
    let over_depth = format!(
        "{{\"version\":3,\"deployment\":{{\"manifest\":{{\"ignored\":{}}}}}}}",
        format!("{}0{}", "[".repeat(130), "]".repeat(130)),
    );
    let over_nodes = format!(
        "{{\"version\":3,\"deployment\":{{\"manifest\":{{\"ignored\":[{}]}}}}}}",
        format!("[{}0],", "0,".repeat(49_999))
            .repeat(20)
            .trim_end_matches(','),
    );
    check_equal(
        parse_pulumi_export(over_nodes.as_bytes()),
        Err(PulumiError::ExportTooComplex),
    )?;
    check_equal(
        parse_pulumi_export(over_depth.as_bytes()),
        Err(PulumiError::ExportTooComplex),
    )?;

    let malformed_documents: &[&[u8]] = &[b"[]", b"null", b"3", br#""text""#, b"{}", b"7"];
    for document in malformed_documents {
        check_equal(
            parse_pulumi_export(document),
            Err(PulumiError::MalformedExport),
        )?;
    }
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[7]}}"#),
        Err(PulumiError::InvalidResource),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[null]}}"#),
        Err(PulumiError::InvalidResource),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"type":"aws:s3/bucket:Bucket"}]}}"#,
        ),
        Err(PulumiError::InvalidUrn),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":7,"type":"aws:s3/bucket:Bucket"}]}}"#,
        ),
        Err(PulumiError::InvalidUrn),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b"}]}}"#,
        ),
        Err(PulumiError::InvalidType),
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("type", json!(7))])
            .map(|export| export.resources().len()),
        Err(PulumiError::InvalidType),
    )?;
    check_equal(
        parse_resource_fields(URN, "not a type", vec![]).map(|export| export.resources().len()),
        Err(PulumiError::InvalidType),
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("id", json!(7))])
            .map(|export| export.resources().len()),
        Err(PulumiError::InvalidId),
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(7))])
            .map(|export| export.resources().len()),
        Err(PulumiError::InvalidProvider),
    )?;
    Ok(())
}

#[test]
fn optional_fields_are_absent_not_invented() -> Result<(), String> {
    let export = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket"}]}}"#,
    )
    .map_err(|error| error.to_string())?;
    check_equal(
        export.stack().map(|stack| stack.as_str()),
        Some("dev::proj"),
    )?;
    let resource = export
        .resources()
        .first()
        .ok_or_else(|| "missing parsed resource".to_owned())?;
    check_equal(resource.id(), None)?;
    check_equal(resource.provider().map(|provider| provider.as_str()), None)?;
    check_equal(resource.urn().as_str(), URN)?;
    check_equal(resource.resource_type(), RESOURCE_TYPE)?;
    Ok(())
}

#[test]
fn null_optional_fields_are_absent_while_invalid_types_reject() -> Result<(), String> {
    let export = parse_resource_fields(
        URN,
        RESOURCE_TYPE,
        vec![("id", Value::Null), ("provider", Value::Null)],
    )
    .map_err(|error| error.to_string())?;
    let resource = export
        .resources()
        .first()
        .ok_or_else(|| "missing parsed resource".to_owned())?;
    check_equal(resource.id(), None)?;
    check_equal(resource.provider().map(|provider| provider.as_str()), None)?;

    for (key, value, expected) in [
        ("delete", json!("true"), PulumiError::InvalidResource),
        (
            "pendingReplacement",
            json!("true"),
            PulumiError::InvalidResource,
        ),
        ("id", json!(""), PulumiError::InvalidId),
        ("id", json!("bad\nid"), PulumiError::InvalidId),
        ("id", json!("bad\tid"), PulumiError::InvalidId),
        ("id", json!(true), PulumiError::InvalidId),
        ("id", json!(["id"]), PulumiError::InvalidId),
        ("provider", json!(""), PulumiError::InvalidProvider),
        ("provider", json!(["urn"]), PulumiError::InvalidProvider),
        ("provider", json!(true), PulumiError::InvalidProvider),
    ] {
        check_equal(
            resource_count_field(URN, RESOURCE_TYPE, key, value),
            Err(expected),
        )?;
    }
    check_equal(
        parse_resource_fields(
            URN,
            RESOURCE_TYPE,
            vec![("pendingReplacement", json!(true)), ("id", json!("old"))],
        ),
        Err(PulumiError::IncompleteExport),
    )?;
    check_true(
        parse_resource_fields(
            URN,
            RESOURCE_TYPE,
            vec![("pendingReplacement", json!(false))],
        )
        .is_ok(),
        "false pendingReplacement rejected",
    )?;
    Ok(())
}

#[test]
fn retired_provider_replacement_resolves_only_live_consumer_in_both_orders() -> Result<(), String> {
    const PROVIDER_URN: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::default";
    const RETIRED_PROVIDER_REFERENCE: &str =
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::retired-provider-id";
    const LIVE_PROVIDER_REFERENCE: &str =
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::live-provider-id";
    const CONSUMER_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::replacement";

    let rows = [
        resource_object(
            PROVIDER_URN,
            "pulumi:providers:aws",
            vec![
                ("id", json!("retired-provider-id")),
                ("delete", json!(true)),
            ],
        ),
        resource_object(
            CONSUMER_URN,
            RESOURCE_TYPE,
            vec![
                ("id", json!("retired-consumer-id")),
                ("delete", json!(true)),
                ("provider", json!(RETIRED_PROVIDER_REFERENCE)),
                (
                    "inputs",
                    json!({"accessKey": "retired-credential", "generation": "retired"}),
                ),
            ],
        ),
        resource_object(
            PROVIDER_URN,
            "pulumi:providers:aws",
            vec![("id", json!("live-provider-id"))],
        ),
        resource_object(
            CONSUMER_URN,
            RESOURCE_TYPE,
            vec![
                ("id", json!("live-consumer-id")),
                ("provider", json!(LIVE_PROVIDER_REFERENCE)),
                (
                    "inputs",
                    json!({"accessKey": "live-credential", "generation": "live"}),
                ),
            ],
        ),
    ];

    for current_rows in [
        rows.to_vec(),
        rows.iter().rev().cloned().collect::<Vec<_>>(),
    ] {
        let bytes = export_bytes(current_rows);
        let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
        check_equal(export.resources().len(), 2)?;
        check_equal(
            export
                .by_urn(PROVIDER_URN)
                .and_then(|provider| provider.id()),
            Some("live-provider-id"),
        )?;
        let consumer = export
            .by_urn(CONSUMER_URN)
            .ok_or("missing live replacement consumer")?;
        check_equal(consumer.id(), Some("live-consumer-id"))?;
        check_equal(
            consumer.provider().map(|provider| provider.as_str()),
            Some(LIVE_PROVIDER_REFERENCE),
        )?;
        check_true(
            export.resources().iter().all(|resource| {
                resource.id() != Some("retired-provider-id")
                    && resource.id() != Some("retired-consumer-id")
            }),
            "retired provider or consumer row leaked into parsed resources",
        )?;

        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
            .map_err(|error| error.to_string())?;
        check_equal(
            previews
                .iter()
                .filter(|preview| preview.declaration_id() == CONSUMER_URN)
                .count(),
            1,
        )?;
        let consumer_preview = previews
            .iter()
            .find(|preview| preview.declaration_id() == CONSUMER_URN)
            .ok_or("missing live replacement consumer preview")?;
        check_true(
            matches!(
                consumer_preview.configuration().property("accessKey"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == "live-credential"
            ),
            "replacement consumer preview exposed a retired credential",
        )?;
        check_true(
            matches!(
                consumer_preview.configuration().property("generation"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == "live"
            ),
            "replacement consumer preview retained the retired row",
        )?;
        check_true(
            previews.iter().all(|preview| {
                !matches!(
                    preview.configuration().property("accessKey"),
                    Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                        if value == "retired-credential"
                )
            }),
            "retired credential leaked into public previews",
        )?;
    }
    Ok(())
}

#[test]
fn retired_provider_lookup_rejects_mismatched_id_or_type_for_deleted_and_live_consumers()
-> Result<(), String> {
    const PROVIDER_URN: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::default";
    const RETIRED_PROVIDER_REFERENCE: &str =
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::retired-provider-id";
    const LIVE_PROVIDER_REFERENCE: &str =
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::live-provider-id";
    const CONSUMER_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::replacement";

    let accepted = export_bytes(vec![
        resource_object(
            PROVIDER_URN,
            "pulumi:providers:aws",
            vec![("id", json!("live-provider-id"))],
        ),
        resource_object(
            CONSUMER_URN,
            RESOURCE_TYPE,
            vec![
                ("provider", json!(LIVE_PROVIDER_REFERENCE)),
                ("inputs", json!({"generation": "recovered"})),
            ],
        ),
    ]);
    let verify_accepted_replay = || -> Result<(), String> {
        let export = parse_pulumi_export(&accepted).map_err(|error| error.to_string())?;
        let consumer = export
            .by_urn(CONSUMER_URN)
            .ok_or("missing accepted replay consumer")?;
        check_equal(export.resources().len(), 2)?;
        check_equal(
            consumer.provider().map(|provider| provider.as_str()),
            Some(LIVE_PROVIDER_REFERENCE),
        )?;
        let previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&accepted))
                .map_err(|error| error.to_string())?;
        let consumer_preview = previews
            .iter()
            .find(|preview| preview.declaration_id() == CONSUMER_URN)
            .ok_or("missing accepted replay consumer preview")?;
        check_true(
            matches!(
                consumer_preview.configuration().property("generation"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == "recovered"
            ),
            "accepted replay preview lost the live consumer input",
        )
    };

    verify_accepted_replay()?;
    for (retired_id, retired_is_custom) in [
        ("different-retired-provider-id", true),
        ("retired-provider-id", false),
    ] {
        for consumer_is_deleted in [true, false] {
            let mut consumer_fields = vec![("provider", json!(RETIRED_PROVIDER_REFERENCE))];
            if consumer_is_deleted {
                consumer_fields.push(("delete", json!(true)));
            }
            let retired_type = if retired_is_custom {
                Vec::new()
            } else {
                vec![("custom", json!(false))]
            };
            let mut rows = vec![
                resource_object(
                    PROVIDER_URN,
                    "pulumi:providers:aws",
                    [
                        vec![("id", json!(retired_id)), ("delete", json!(true))],
                        retired_type.clone(),
                    ]
                    .concat(),
                ),
                resource_object(
                    PROVIDER_URN,
                    "pulumi:providers:aws",
                    vec![("id", json!("live-provider-id"))],
                ),
                resource_object(CONSUMER_URN, RESOURCE_TYPE, consumer_fields),
            ];
            if consumer_is_deleted {
                rows.push(resource_object(
                    CONSUMER_URN,
                    RESOURCE_TYPE,
                    vec![
                        ("provider", json!(LIVE_PROVIDER_REFERENCE)),
                        ("inputs", json!({"generation": "recovered"})),
                    ],
                ));
            }
            for ordered_rows in [rows.clone(), rows.iter().rev().cloned().collect::<Vec<_>>()] {
                let rejected = export_bytes(ordered_rows);
                check_equal(
                    parse_pulumi_export(&rejected),
                    Err(PulumiError::InvalidProvider),
                )?;
                check_equal(
                    preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&rejected)),
                    Err(DeclaredConfigPreviewError::Pulumi(
                        PulumiError::InvalidProvider,
                    )),
                )?;
                verify_accepted_replay()?;
            }
        }
    }
    Ok(())
}

#[test]
fn unsupported_and_malformed_version_edges_reject() -> Result<(), String> {
    let valid = parse_pulumi_export(&valid_export());
    check_true(valid.is_ok(), "expected valid export to parse")?;
    check_true(
        parse_pulumi_export(&valid_v4_export()).is_ok(),
        "expected supported v4 export to parse",
    )?;
    for version in [0_i64, 2, 5, 99, -1] {
        let null_deployment = json!({"version": version, "deployment": null})
            .to_string()
            .into_bytes();
        check_equal(
            parse_pulumi_export(&null_deployment),
            Err(PulumiError::UnsupportedVersion(version)),
        )?;
        let bytes = json!({"version": version, "deployment": {"resources": []}})
            .to_string()
            .into_bytes();
        check_equal(
            parse_pulumi_export(&bytes),
            Err(PulumiError::UnsupportedVersion(version)),
        )?;
        let missing_deployment = json!({"version": version}).to_string().into_bytes();
        check_equal(
            parse_pulumi_export(&missing_deployment),
            Err(PulumiError::UnsupportedVersion(version)),
        )?;
    }
    for document in [
        r#"{"deployment":{"resources":[]}}"#,
        r#"{"version":null,"deployment":{"resources":[]}}"#,
        r#"{"version":"3","deployment":{"resources":[]}}"#,
        r#"{"version":3.0,"deployment":{"resources":[]}}"#,
        r#"{"version":true,"deployment":{"resources":[]}}"#,
        r#"{"version":18446744073709551616,"deployment":{"resources":[]}}"#,
    ] {
        check_equal(
            parse_pulumi_export(document.as_bytes()),
            Err(PulumiError::MalformedExport),
        )?;
    }
    check_equal(
        parse_pulumi_export(&valid_export()).map(|export| export.resources().len()),
        Ok(1),
    )?;
    Ok(())
}
