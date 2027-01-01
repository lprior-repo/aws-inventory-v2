use super::{
    PROVIDER_REF, PROVIDER_URN, QUALIFIED_PROVIDER_REF, RESOURCE_TYPE, SPOOFED_TYPE, URN,
    check_equal, check_true, export_bytes, parse_resource_fields, resource_object,
};
use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreviewError, DeclaredConfigPreviewInput, DeclaredPropertyValue, DeclaredValue,
    preview_declared_configurations,
};
use inventory_assessment::iac::pulumi_export::{
    PulumiError, PulumiProviderReference, PulumiUrn, parse_pulumi_export,
};
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn component_length_boundaries_accept_exact_and_reject_overlong() -> Result<(), String> {
    let max_stack = "a".repeat(128);
    let max_project = "p".repeat(128);
    let max_name = "n".repeat(256);
    for urn in [
        format!("urn:pulumi:{max_stack}::proj::{RESOURCE_TYPE}::b"),
        format!("urn:pulumi:dev::{max_project}::{RESOURCE_TYPE}::b"),
        format!("urn:pulumi:dev::proj::{RESOURCE_TYPE}::{max_name}"),
    ] {
        check_true(urn.len() <= 512, "exact component URN exceeded total limit")?;
        check_true(
            PulumiUrn::parse(&urn).is_ok(),
            "exact component URN rejected",
        )?;
    }

    let over_stack = "a".repeat(129);
    let over_project = "p".repeat(129);
    let over_name = "n".repeat(257);
    for urn in [
        format!("urn:pulumi:{over_stack}::proj::{RESOURCE_TYPE}::b"),
        format!("urn:pulumi:dev::{over_project}::{RESOURCE_TYPE}::b"),
        format!("urn:pulumi:dev::proj::{RESOURCE_TYPE}::{over_name}"),
    ] {
        check_equal(PulumiUrn::parse(&urn), Err(PulumiError::InvalidUrn))?;
    }

    let prefix_len = 11 + max_stack.len() + 2 + max_project.len() + 2 + RESOURCE_TYPE.len() + 2;
    let exact_name_len = 512_usize.saturating_sub(prefix_len);
    check_equal(exact_name_len, 219)?;
    let urn_512 = format!(
        "urn:pulumi:{max_stack}::{max_project}::{RESOURCE_TYPE}::{}",
        "n".repeat(exact_name_len)
    );
    check_equal(urn_512.len(), 512)?;
    check_true(PulumiUrn::parse(&urn_512).is_ok(), "512-byte URN rejected")?;
    let urn_513 = format!("{urn_512}n");
    check_equal(urn_513.len(), 513)?;
    check_equal(PulumiUrn::parse(&urn_513), Err(PulumiError::InvalidUrn))?;

    let urn_type_492 = format!("{}:m:t", "x".repeat(488));
    check_equal(urn_type_492.len(), 492)?;
    let urn_type_512 = format!("urn:pulumi:s::p::{urn_type_492}::n");
    check_equal(urn_type_512.len(), 512)?;
    check_true(
        PulumiUrn::parse(&urn_type_512).is_ok(),
        "512-byte URN with long type rejected",
    )?;
    let urn_type_493 = format!("{}:m:t", "x".repeat(489));
    let urn_type_513 = format!("urn:pulumi:s::p::{urn_type_493}::n");
    check_equal(urn_type_513.len(), 513)?;
    check_equal(
        PulumiUrn::parse(&urn_type_513),
        Err(PulumiError::InvalidUrn),
    )?;

    let id_512 = "i".repeat(512);
    let id_4096 = format!("my-bucket/{}", "x".repeat(4086));
    let id_4097 = format!("{id_4096}x");
    check_true(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("id", json!(id_512))]).is_ok(),
        "512-byte id rejected",
    )?;
    let parsed_object_id =
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("id", json!(id_4096.as_str()))])
            .map_err(|error| error.to_string())?;
    check_equal(id_4096.len(), 4096)?;
    check_equal(
        parsed_object_id
            .resources()
            .first()
            .and_then(|resource| resource.id()),
        Some(id_4096.as_str()),
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("id", json!(id_4097))])
            .map(|export| export.resources().len()),
        Err(PulumiError::InvalidId),
    )?;

    let provider_base = "urn:pulumi:dev::proj::pulumi:providers:aws::default::";
    let provider_512 = format!("{provider_base}{id_512}");
    let provider_4096 = format!("{provider_base}{id_4096}");
    let provider_4097 = format!("{provider_base}{id_4097}");
    check_equal(provider_512.len(), 565)?;
    check_true(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(provider_512))]).is_ok(),
        "512-byte provider suffix rejected",
    )?;
    check_true(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(provider_4096))]).is_ok(),
        "4096-byte provider suffix rejected",
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(provider_4097))])
            .map(|export| export.resources().len()),
        Err(PulumiError::InvalidProvider),
    )?;

    Ok(())
}

#[test]
fn provider_reference_bounds_apply_to_base_and_suffix_independently() -> Result<(), String> {
    let stack = "a".repeat(128);
    let project = "p".repeat(128);
    let name = "n".repeat(219);
    let urn = format!("urn:pulumi:{stack}::{project}::{RESOURCE_TYPE}::b");
    let base = format!("urn:pulumi:{stack}::{project}::pulumi:providers:aws::{name}");
    check_equal(base.len(), 512)?;

    for suffix_len in [512, 513, 4096] {
        let provider = format!("{base}::{:s<suffix_len$}", "");
        let parsed =
            PulumiProviderReference::parse(&provider).map_err(|error| error.to_string())?;
        check_equal(parsed.as_str(), provider.as_str())?;
        let export = parse_resource_fields(
            &urn,
            RESOURCE_TYPE,
            vec![("provider", json!(provider.as_str()))],
        )
        .map_err(|error| error.to_string())?;
        check_equal(
            export
                .by_urn(&urn)
                .and_then(|resource| resource.provider())
                .map(PulumiProviderReference::as_str),
            Some(provider.as_str()),
        )?;
    }
    for provider in [format!("{base}::{:s<4097}", ""), format!("{base}n::id")] {
        check_equal(
            PulumiProviderReference::parse(&provider),
            Err(PulumiError::InvalidProvider),
        )?;
        check_equal(
            parse_resource_fields(&urn, RESOURCE_TYPE, vec![("provider", json!(provider))]),
            Err(PulumiError::InvalidProvider),
        )?;
    }
    Ok(())
}

#[test]
fn resource_type_and_segment_characters_reject_adjacent_invalid_values() -> Result<(), String> {
    for resource_type in [
        "aws:s3/bucket:Bucket ",
        "aws:s3/bucket:Bucket\n",
        "",
        "aws:s3/bucket:Bucket\tx",
    ] {
        let urn = format!("urn:pulumi:dev::proj::{resource_type}::b");
        check_equal(PulumiUrn::parse(&urn), Err(PulumiError::InvalidUrn))?;
        check_equal(
            parse_resource_fields(&urn, RESOURCE_TYPE, vec![])
                .map(|export| export.resources().len()),
            Err(PulumiError::InvalidUrn),
        )?;
        check_equal(
            parse_resource_fields(URN, resource_type, vec![])
                .map(|export| export.resources().len()),
            Err(PulumiError::InvalidType),
        )?;
    }
    for component_type in ["1local_component", "9vendor_component", "aws_s3_bucket"] {
        let urn = format!("urn:pulumi:dev::proj::{component_type}::b");
        check_true(
            PulumiUrn::parse(&urn).is_ok(),
            "local component URN rejected",
        )?;
        check_equal(
            parse_resource_fields(&urn, component_type, vec![("custom", json!(false))])
                .map(|export| export.resources().len()),
            Ok(1),
        )?;
        check_equal(
            parse_resource_fields(&urn, component_type, vec![("custom", json!(true))])
                .map(|export| export.resources().len()),
            Err(PulumiError::InvalidType),
        )?;
        check_equal(
            parse_resource_fields(&urn, component_type, vec![]),
            Err(PulumiError::InvalidType),
        )?;
    }
    let nested_parent = "urn:pulumi:dev::proj::app::Parent$aws:s3/bucket:Bucket::child";
    check_equal(
        parse_resource_fields(nested_parent, RESOURCE_TYPE, vec![]),
        Err(PulumiError::InvalidType),
    )?;
    let component = "urn:pulumi:dev::proj::Group::logs::";
    let simple = parse_resource_fields(component, "Group", vec![("custom", json!(false))])
        .map_err(|error| error.to_string())?;
    check_equal(
        PulumiUrn::parse(component).as_ref().ok(),
        simple.by_urn(component).map(|row| row.urn()),
    )?;
    let empty_module_type = "aws::BucketObject";
    let empty_module_urn = format!("urn:pulumi:dev::proj::{empty_module_type}::object");
    let nested_empty_module_urn =
        "urn:pulumi:dev::proj::parent:mod:Component$aws::BucketObject::access logs::blue";
    let nested_empty_module =
        parse_resource_fields(nested_empty_module_urn, empty_module_type, vec![])
            .map_err(|error| error.to_string())?;
    let nested_resource = nested_empty_module
        .by_urn(nested_empty_module_urn)
        .ok_or("missing nested empty-module resource")?;
    check_equal(nested_resource.urn().as_str(), nested_empty_module_urn)?;
    check_equal(nested_resource.resource_type(), empty_module_type)?;
    check_equal(
        parse_resource_fields(&empty_module_urn, empty_module_type, vec![])
            .map(|export| export.resources().len()),
        Ok(1),
    )?;
    for invalid_custom_type in ["1aws:s3/bucket:Bucket", "aws:s3:Bucket:Extra"] {
        let invalid_urn = format!("urn:pulumi:dev::proj::{invalid_custom_type}::resource");
        check_equal(PulumiUrn::parse(&invalid_urn), Err(PulumiError::InvalidUrn))?;
        check_equal(
            parse_resource_fields(&invalid_urn, invalid_custom_type, vec![])
                .map(|export| export.resources().len()),
            Err(PulumiError::InvalidUrn),
        )?;
    }
    for urn in [
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b\n",
        "urn:pulumi:dev ::proj::aws:s3/bucket:Bucket::b",
        "urn:pulumi:dev::pro ject::aws:s3/bucket:Bucket::b",
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b\tc",
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::",
        "urn:pulumi:::proj::aws:s3/bucket:Bucket::b",
        "urn:pulumi:dev::::aws:s3/bucket:Bucket::b",
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket",
        "pulumi:dev::proj::aws:s3/bucket:Bucket::b",
    ] {
        check_equal(PulumiUrn::parse(urn), Err(PulumiError::InvalidUrn))?;
    }
    Ok(())
}

#[test]
fn nested_custom_type_requires_matching_parent_type_independent_of_row_order() -> Result<(), String>
{
    let parent_urn = "urn:pulumi:dev::proj::Group::logs::p";
    let child_urn = "urn:pulumi:dev::proj::Group::logs$aws:sns/topic:Topic::b";
    let legitimate_parent = resource_object(
        parent_urn,
        "Group::logs",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "parent"})),
        ],
    );
    let false_parent = resource_object(
        parent_urn,
        "Group",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "parent"})),
        ],
    );
    let child = resource_object(
        child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(parent_urn)),
            ("inputs", json!({"value": "child"})),
        ],
    );

    for (rows, expected_urns, expected_values) in [
        (
            vec![legitimate_parent.clone(), child.clone()],
            [parent_urn, child_urn],
            ["parent", "child"],
        ),
        (
            vec![child.clone(), legitimate_parent.clone()],
            [child_urn, parent_urn],
            ["child", "parent"],
        ),
    ] {
        let bytes = export_bytes(rows);
        let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
        check_equal(export.resources().len(), 2)?;
        check_equal(
            export
                .by_urn(parent_urn)
                .map(|resource| resource.resource_type()),
            Some("Group::logs"),
        )?;
        check_equal(
            export
                .by_urn(child_urn)
                .map(|resource| resource.resource_type()),
            Some("aws:sns/topic:Topic"),
        )?;
        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
            .map_err(|error| error.to_string())?;
        check_equal(previews.len(), 2)?;
        check_equal(
            previews
                .iter()
                .map(|preview| preview.declaration_id())
                .collect::<Vec<_>>(),
            expected_urns.to_vec(),
        )?;
        for (preview, expected_value) in previews.iter().zip(expected_values) {
            check_true(
                matches!(
                    preview.configuration().property("value"),
                    Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                        if value == expected_value
                ),
                "parent reordering paired preview properties with the wrong resource",
            )?;
        }
    }

    for rows in [
        vec![false_parent.clone(), child.clone()],
        vec![child, false_parent],
    ] {
        let bytes = export_bytes(rows);
        check_true(
            matches!(
                parse_pulumi_export(&bytes),
                Err(PulumiError::InvalidUrn | PulumiError::InvalidType)
            ),
            "a parent name prefix was accepted as evidence of its qualified type",
        )?;
        check_true(
            matches!(
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes)),
                Err(DeclaredConfigPreviewError::Pulumi(_))
            ),
            "consumer preview published a child with false parent type evidence",
        )?;
    }
    Ok(())
}

#[test]
fn declared_component_preserves_punctuated_logical_name() -> Result<(), String> {
    let urn = "urn:pulumi:dev::proj::app::Parent$aws:m:T::b";
    let bytes = export_bytes(vec![resource_object(
        urn,
        "app",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "punctuated"})),
        ],
    )]);
    let constructed = PulumiUrn::parse(urn).map_err(|error| error.to_string())?;
    check_equal(constructed.key(), urn)?;

    let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
    let resource = export.by_urn(urn).ok_or("missing punctuated component")?;
    check_equal(resource.urn(), &constructed)?;
    check_equal(resource.resource_type(), "app")?;

    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
        .map_err(|error| error.to_string())?;
    check_equal(
        previews
            .iter()
            .map(|preview| preview.declaration_id())
            .collect::<Vec<_>>(),
        vec![urn],
    )?;
    let preview = previews
        .first()
        .ok_or("missing punctuated component preview")?;
    check_equal(preview.configuration().resource_type(), "app")?;
    check_true(
        matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "punctuated"
        ),
        "punctuated component preview lost its input",
    )?;
    Ok(())
}

#[test]
fn single_colon_component_parent_has_constructor_export_and_preview_parity() -> Result<(), String> {
    const PARENT_URN: &str = "urn:pulumi:dev::proj::Group:Parent::component";
    let child_urn = "urn:pulumi:dev::proj::Group:Parent$aws:sns/topic:Topic::child";
    let spoofed_child_urn = "urn:pulumi:dev::proj::Group:Parentish$aws:sns/topic:Topic::child";
    let parent = resource_object(
        PARENT_URN,
        "Group:Parent",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "component"})),
        ],
    );
    let child = |urn| {
        resource_object(
            urn,
            "aws:sns/topic:Topic",
            vec![
                ("custom", json!(true)),
                ("parent", json!(PARENT_URN)),
                ("inputs", json!({"value": "child"})),
            ],
        )
    };

    let constructed = PulumiUrn::parse(child_urn).map_err(|error| error.to_string())?;
    check_equal(constructed.key(), child_urn)?;
    let valid_bytes = export_bytes(vec![parent.clone(), child(child_urn)]);
    let export = parse_pulumi_export(&valid_bytes).map_err(|error| error.to_string())?;
    let resource = export
        .by_urn(child_urn)
        .ok_or("missing child under single-colon component")?;
    check_equal(resource.urn(), &constructed)?;
    check_equal(resource.resource_type(), "aws:sns/topic:Topic")?;

    let previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_bytes))
            .map_err(|error| error.to_string())?;
    check_equal(previews.len(), 2)?;
    let preview = previews
        .iter()
        .find(|preview| preview.declaration_id() == child_urn)
        .ok_or("missing preview under single-colon component")?;
    check_equal(
        preview.configuration().resource_type(),
        "aws:sns/topic:Topic",
    )?;
    check_true(
        matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value))) if value == "child"
        ),
        "single-colon component preview did not preserve the child input",
    )?;

    let spoofed_constructed =
        PulumiUrn::parse(spoofed_child_urn).map_err(|error| error.to_string())?;
    check_equal(spoofed_constructed.key(), spoofed_child_urn)?;
    let spoofed_bytes = export_bytes(vec![parent, child(spoofed_child_urn)]);
    check_equal(
        parse_pulumi_export(&spoofed_bytes),
        Err(PulumiError::InvalidUrn),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&spoofed_bytes)),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidUrn)),
    )?;

    Ok(())
}

#[test]
fn resolved_parent_wrong_prefix_rejects_and_stack_parent_remains_valid() -> Result<(), String> {
    let parent_urn = "urn:pulumi:dev::proj::Group::p";
    let valid_child_urn = "urn:pulumi:dev::proj::Group$aws:sns/topic:Topic::b";
    let wrong_prefix_child_urn = "urn:pulumi:dev::proj::Other$aws:sns/topic:Topic::b";
    let parent = resource_object(
        parent_urn,
        "Group",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "parent"})),
        ],
    );
    let valid_child = resource_object(
        valid_child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(parent_urn)),
            ("inputs", json!({"value": "child"})),
        ],
    );
    let wrong_prefix_child = resource_object(
        wrong_prefix_child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(parent_urn)),
            ("inputs", json!({"value": "child"})),
        ],
    );

    for (valid_rows, invalid_rows) in [
        (
            vec![parent.clone(), valid_child.clone()],
            vec![parent.clone(), wrong_prefix_child.clone()],
        ),
        (
            vec![valid_child.clone(), parent.clone()],
            vec![wrong_prefix_child.clone(), parent.clone()],
        ),
    ] {
        let valid_bytes = export_bytes(valid_rows);
        let valid_export = parse_pulumi_export(&valid_bytes).map_err(|error| error.to_string())?;
        check_equal(valid_export.resources().len(), 2)?;
        check_equal(
            valid_export
                .by_urn(valid_child_urn)
                .map(|resource| resource.resource_type()),
            Some("aws:sns/topic:Topic"),
        )?;
        let valid_previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_bytes))
                .map_err(|error| error.to_string())?;
        check_true(
            valid_previews
                .iter()
                .any(|preview| preview.declaration_id() == valid_child_urn),
            "valid child with a matching known-parent prefix was not previewed",
        )?;

        let invalid_bytes = export_bytes(invalid_rows);
        check_true(
            matches!(
                parse_pulumi_export(&invalid_bytes),
                Err(PulumiError::InvalidUrn | PulumiError::InvalidType)
            ),
            "child with a wrong prefix was accepted for a resolved parent",
        )?;
        check_true(
            matches!(
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&invalid_bytes)),
                Err(DeclaredConfigPreviewError::Pulumi(_))
            ),
            "preview published a child with a wrong resolved-parent prefix",
        )?;

        let recovered_export =
            parse_pulumi_export(&valid_bytes).map_err(|error| error.to_string())?;
        check_equal(recovered_export.resources().len(), 2)?;
        let recovered_previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_bytes))
                .map_err(|error| error.to_string())?;
        check_true(
            recovered_previews
                .iter()
                .any(|preview| preview.declaration_id() == valid_child_urn),
            "valid preview did not recover after rejecting the wrong-prefix export",
        )?;
    }

    let unqualified_child_urn = "urn:pulumi:dev::proj::aws:sns/topic:Topic::b";
    let unqualified_child = resource_object(
        unqualified_child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(parent_urn)),
            ("inputs", json!({"value": "child"})),
        ],
    );
    for (invalid_rows, valid_rows) in [
        (
            vec![parent.clone(), unqualified_child.clone()],
            vec![parent.clone(), valid_child.clone()],
        ),
        (
            vec![unqualified_child.clone(), parent.clone()],
            vec![valid_child.clone(), parent.clone()],
        ),
    ] {
        let invalid_bytes = export_bytes(invalid_rows);
        check_true(
            matches!(
                parse_pulumi_export(&invalid_bytes),
                Err(PulumiError::InvalidUrn | PulumiError::InvalidType)
            ),
            "an unqualified child was accepted for an explicitly resolved component parent",
        )?;
        check_true(
            matches!(
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&invalid_bytes)),
                Err(DeclaredConfigPreviewError::Pulumi(_))
            ),
            "preview published an unqualified child of a resolved component parent",
        )?;

        let valid_bytes = export_bytes(valid_rows);
        let recovered_export =
            parse_pulumi_export(&valid_bytes).map_err(|error| error.to_string())?;
        check_equal(recovered_export.resources().len(), 2)?;
        check_true(
            recovered_export.by_urn(valid_child_urn).is_some(),
            "valid qualified child did not recover after unqualified-child rejection",
        )?;
        let recovered_previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_bytes))
                .map_err(|error| error.to_string())?;
        check_true(
            recovered_previews
                .iter()
                .any(|preview| preview.declaration_id() == valid_child_urn),
            "valid preview did not recover after unqualified-child rejection",
        )?;
    }

    let stack_urn = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev";
    let stack = resource_object(stack_urn, "pulumi:pulumi:Stack", vec![]);
    let qualified_stack_child = resource_object(
        wrong_prefix_child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(stack_urn)),
            ("inputs", json!({"value": "qualified stack child"})),
        ],
    );
    let stack_child_urn = "urn:pulumi:dev::proj::aws:sns/topic:Topic::b";
    let stack_child = resource_object(
        stack_child_urn,
        "aws:sns/topic:Topic",
        vec![
            ("custom", json!(true)),
            ("parent", json!(stack_urn)),
            ("inputs", json!({"value": "stack child"})),
        ],
    );
    for (invalid_rows, valid_rows) in [
        (
            vec![stack.clone(), qualified_stack_child.clone()],
            vec![stack.clone(), stack_child.clone()],
        ),
        (
            vec![qualified_stack_child.clone(), stack.clone()],
            vec![stack_child.clone(), stack.clone()],
        ),
    ] {
        let invalid_bytes = export_bytes(invalid_rows);
        check_true(
            matches!(
                parse_pulumi_export(&invalid_bytes),
                Err(PulumiError::InvalidUrn | PulumiError::InvalidType)
            ),
            "qualified child was accepted under the stack root",
        )?;
        check_true(
            matches!(
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&invalid_bytes)),
                Err(DeclaredConfigPreviewError::Pulumi(_))
            ),
            "preview published a qualified child under the stack root",
        )?;

        let valid_bytes = export_bytes(valid_rows);
        let valid_export = parse_pulumi_export(&valid_bytes).map_err(|error| error.to_string())?;
        check_equal(valid_export.resources().len(), 2)?;
        check_true(
            valid_export.by_urn(stack_child_urn).is_some(),
            "unqualified stack child was rejected after qualified-child rejection",
        )?;
        let valid_previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid_bytes))
                .map_err(|error| error.to_string())?;
        check_true(
            valid_previews
                .iter()
                .any(|preview| preview.declaration_id() == stack_child_urn),
            "unqualified stack child preview did not recover after rejection",
        )?;
    }
    Ok(())
}

const PROVIDER_TYPE: &str = "pulumi:providers:aws";
const LIVE_PROVIDER_ID: &str = "provider-id";
const AMBIGUOUS_PROVIDER_URN: &str =
    "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws:::west";

#[test]
fn component_provider_reference_resolves_through_parser_and_preview() -> Result<(), String> {
    let component_urn = "urn:pulumi:dev::proj::app::Component::component";
    let child_urn = "urn:pulumi:dev::proj::app::Component$aws:s3/bucket:Bucket::child";
    for provider_urn in [
        "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws::west",
        AMBIGUOUS_PROVIDER_URN,
    ] {
        check_provider_id_conflict_and_replay(provider_urn, child_urn, Some(component_urn))?;
    }
    Ok(())
}

#[test]
fn unqualified_provider_reference_rejects_id_conflicts_and_replays() -> Result<(), String> {
    check_provider_id_conflict_and_replay(PROVIDER_URN, URN, None)
}

#[test]
fn absent_provider_row_preserves_reference_grammar_policy() -> Result<(), String> {
    let consumer = |reference: &str| {
        export_bytes(vec![resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("provider", json!(reference))],
        )])
    };
    check_invalid_provider(&consumer(QUALIFIED_PROVIDER_REF))?;
    {
        let reference = PROVIDER_REF;
        let bytes = consumer(reference);
        let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
        check_equal(export.resources().len(), 1)?;
        check_equal(
            export
                .by_urn(URN)
                .and_then(|row| row.provider())
                .map(PulumiProviderReference::as_str),
            Some(reference),
        )?;
        let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
            .map_err(|error| error.to_string())?;
        check_equal(previews.len(), 1)?;
        check_equal(
            previews.first().map(|preview| preview.declaration_id()),
            Some(URN),
        )?;
    }
    let ambiguous = format!("{AMBIGUOUS_PROVIDER_URN}::{LIVE_PROVIDER_ID}");
    check_invalid_provider(&consumer(&ambiguous))
}

fn check_provider_id_conflict_and_replay(
    provider_urn: &str,
    consumer_urn: &str,
    component_urn: Option<&str>,
) -> Result<(), String> {
    let correct = format!("{provider_urn}::{LIVE_PROVIDER_ID}");
    let conflict = format!("{provider_urn}::provider-ID");
    for reverse in [false, true] {
        let fixture = |reference| {
            provider_binding_bytes(
                provider_urn,
                consumer_urn,
                component_urn,
                reference,
                reverse,
            )
        };
        let valid = fixture(&correct);
        let export = parse_pulumi_export(&valid).map_err(|error| error.to_string())?;
        check_equal(
            export.by_urn(provider_urn).and_then(|row| row.id()),
            Some(LIVE_PROVIDER_ID),
        )?;
        check_equal(
            export
                .by_urn(consumer_urn)
                .and_then(|row| row.provider())
                .map(PulumiProviderReference::as_str),
            Some(correct.as_str()),
        )?;

        let preview =
            || preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid));
        let previews = preview().map_err(|error| error.to_string())?;
        let expected_count = if component_urn.is_some() { 3 } else { 2 };
        check_equal(export.resources().len(), expected_count)?;
        check_equal(previews.len(), expected_count)?;
        let child = previews
            .iter()
            .find(|row| row.declaration_id() == consumer_urn)
            .ok_or("missing provider-backed child preview")?;
        check_true(
            matches!(
                child.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value))) if value == "child"
            ),
            "provider-backed child preview did not preserve its input",
        )?;

        check_invalid_provider(&fixture(&conflict))
            .map_err(|error| format!("{provider_urn}, reverse={reverse}: {error}"))?;
        check_equal(
            (parse_pulumi_export(&valid), preview()),
            (Ok(export), Ok(previews)),
        )?;
    }
    Ok(())
}

fn provider_binding_bytes(
    provider_urn: &str,
    consumer_urn: &str,
    component_urn: Option<&str>,
    reference: &str,
    reverse: bool,
) -> Vec<u8> {
    let mut rows = Vec::with_capacity(3);
    let mut provider = vec![("custom", json!(true)), ("id", json!(LIVE_PROVIDER_ID))];
    let mut consumer = vec![
        ("custom", json!(true)),
        ("provider", json!(reference)),
        ("inputs", json!({"value": "child"})),
    ];
    if let Some(urn) = component_urn {
        rows.push(resource_object(
            urn,
            "app::Component",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "component"})),
            ],
        ));
        provider.push(("parent", json!(urn)));
        consumer.push(("parent", json!(urn)));
    }
    rows.push(resource_object(provider_urn, PROVIDER_TYPE, provider));
    rows.push(resource_object(consumer_urn, RESOURCE_TYPE, consumer));
    if reverse {
        rows.reverse();
    }
    export_bytes(rows)
}

fn check_invalid_provider(bytes: &[u8]) -> Result<(), String> {
    check_equal(
        (
            parse_pulumi_export(bytes),
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes)),
        ),
        (
            Err(PulumiError::InvalidProvider),
            Err(DeclaredConfigPreviewError::Pulumi(
                PulumiError::InvalidProvider,
            )),
        ),
    )
}

#[test]
fn provider_reference_cycles_reject_and_corrective_replay_accepts_legal_chains()
-> Result<(), String> {
    const PROVIDER_A: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::provider-a";
    const PROVIDER_B: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::provider-b";
    const CONSUMER: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::consumer";
    const PROVIDER_A_ID: &str = "provider-a-id";
    const PROVIDER_B_ID: &str = "provider-b-id";
    let provider_a_reference = format!("{PROVIDER_A}::{PROVIDER_A_ID}");
    let provider_b_reference = format!("{PROVIDER_B}::{PROVIDER_B_ID}");
    let graph_bytes = |cyclic: bool, reverse: bool| {
        let provider_a = resource_object(
            PROVIDER_A,
            PROVIDER_TYPE,
            vec![
                ("custom", json!(true)),
                ("id", json!(PROVIDER_A_ID)),
                ("provider", json!(provider_b_reference)),
                ("inputs", json!({"value": "provider-a"})),
            ],
        );
        let mut provider_b_fields = vec![
            ("custom", json!(true)),
            ("id", json!(PROVIDER_B_ID)),
            ("inputs", json!({"value": "provider-b"})),
        ];
        if cyclic {
            provider_b_fields.push(("provider", json!(provider_a_reference)));
        }
        let provider_b = resource_object(PROVIDER_B, PROVIDER_TYPE, provider_b_fields);
        let consumer = resource_object(
            CONSUMER,
            RESOURCE_TYPE,
            vec![
                ("custom", json!(true)),
                ("provider", json!(provider_a_reference)),
                ("inputs", json!({"value": "consumer"})),
            ],
        );
        let rows = vec![consumer, provider_a, provider_b];
        export_bytes(if reverse {
            rows.into_iter().rev().collect()
        } else {
            rows
        })
    };

    for reverse in [false, true] {
        let legal = graph_bytes(false, reverse);
        let expected_urns = if reverse {
            [PROVIDER_B, PROVIDER_A, CONSUMER]
        } else {
            [CONSUMER, PROVIDER_A, PROVIDER_B]
        };
        let expected_values = if reverse {
            ["provider-b", "provider-a", "consumer"]
        } else {
            ["consumer", "provider-a", "provider-b"]
        };
        let export = parse_pulumi_export(&legal).map_err(|error| error.to_string())?;
        check_true(
            export
                .declarations()
                .map(|resource| resource.urn().key())
                .eq(expected_urns),
            "provider chain changed declaration order",
        )?;
        check_equal(export.resources().len(), 3)?;
        for (urn, reference) in [
            (PROVIDER_A, &provider_b_reference),
            (CONSUMER, &provider_a_reference),
        ] {
            check_equal(
                export
                    .by_urn(urn)
                    .and_then(|row| row.provider())
                    .map(PulumiProviderReference::as_str),
                Some(reference.as_str()),
            )?;
        }

        let preview =
            || preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&legal));
        let previews = preview().map_err(|error| error.to_string())?;
        check_true(
            previews
                .iter()
                .map(|row| row.declaration_id())
                .eq(expected_urns),
            "provider chain changed preview order",
        )?;
        for (row, expected_value) in previews.iter().zip(expected_values) {
            check_true(
                matches!(
                    row.configuration().property("value"),
                    Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                        if value == expected_value
                ),
                "ordered provider-chain preview paired the wrong input with a resource",
            )?;
        }
        check_equal(previews.len(), 3)?;

        let cyclic = graph_bytes(true, reverse);
        check_equal(
            (
                parse_pulumi_export(&cyclic),
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&cyclic)),
            ),
            (
                Err(PulumiError::InvalidProvider),
                Err(DeclaredConfigPreviewError::Pulumi(
                    PulumiError::InvalidProvider,
                )),
            ),
        )?;
        check_equal(parse_pulumi_export(&legal), Ok(export))?;
        check_equal(preview(), Ok(previews))?;
    }
    Ok(())
}

#[test]
fn component_urn_at_308_bytes_has_constructor_export_and_preview_parity() -> Result<(), String> {
    let component_type = "Group:::abcdefghijklmnopqrst";
    let urn = format!(
        "urn:pulumi:dev::proj::{component_type}::{}",
        "n".repeat(256)
    );
    check_equal(urn.len(), 308)?;
    let constructed = PulumiUrn::parse(&urn).map_err(|error| error.to_string())?;
    check_equal(constructed.key(), urn.as_str())?;

    let bytes = export_bytes(vec![resource_object(
        &urn,
        component_type,
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "accepted"})),
        ],
    )]);
    let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
    let resource = export.by_urn(&urn).ok_or("missing 308-byte component")?;
    check_equal(resource.urn(), &constructed)?;
    check_equal(resource.resource_type(), component_type)?;

    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
        .map_err(|error| error.to_string())?;
    check_equal(previews.len(), 1)?;
    let preview = previews
        .first()
        .ok_or("missing 308-byte component preview")?;
    check_equal(preview.declaration_id(), urn.as_str())?;
    check_equal(preview.configuration().resource_type(), component_type)?;
    check_true(
        matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "accepted"
        ),
        "308-byte component preview did not preserve its input",
    )?;
    Ok(())
}

#[test]
fn ambiguous_component_boundaries_preserve_constructor_and_export_parity() -> Result<(), String> {
    let ambiguous_name = "urn:pulumi:dev::proj::Group::logs$$blue::daily";
    let parsed = PulumiUrn::parse(ambiguous_name).map_err(|error| error.to_string())?;
    check_equal(parsed.key(), ambiguous_name)?;
    let export = parse_resource_fields(ambiguous_name, "Group", vec![("custom", json!(false))])
        .map_err(|error| error.to_string())?;
    let resource = export
        .by_urn(ambiguous_name)
        .ok_or("missing ambiguous component resource")?;
    check_equal(resource.urn().key(), ambiguous_name)?;
    check_equal(resource.resource_type(), "Group")?;

    let ambiguous_boundary = "urn:pulumi:dev::proj::Group::x$Other::b";
    let original_bytes = export_bytes(vec![resource_object(
        ambiguous_boundary,
        "Group",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "original"})),
        ],
    )]);
    let original_export =
        parse_pulumi_export(&original_bytes).map_err(|error| error.to_string())?;
    let original_resource = original_export
        .by_urn(ambiguous_boundary)
        .ok_or("missing original-boundary component resource")?;
    check_equal(original_resource.resource_type(), "Group")?;
    let original_previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&original_bytes))
            .map_err(|error| error.to_string())?;
    check_equal(original_previews.len(), 1)?;
    let original_preview = original_previews
        .first()
        .ok_or("missing original-boundary component preview")?;
    check_equal(original_preview.declaration_id(), ambiguous_boundary)?;
    check_equal(original_preview.configuration().resource_type(), "Group")?;
    check_true(
        matches!(
            original_preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "original"
        ),
        "original-boundary preview did not preserve its input",
    )?;

    let parentless_other_bytes = export_bytes(vec![resource_object(
        ambiguous_boundary,
        "Other",
        vec![("custom", json!(false))],
    )]);
    check_equal(
        parse_pulumi_export(&parentless_other_bytes),
        Err(PulumiError::InvalidType),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(
            &parentless_other_bytes,
        )),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidType)),
    )?;

    let resolved_parent_urn = "urn:pulumi:dev::proj::Group::x::parent";
    let resolved_parent_bytes = export_bytes(vec![
        resource_object(
            resolved_parent_urn,
            "Group::x",
            vec![("custom", json!(false))],
        ),
        resource_object(
            ambiguous_boundary,
            "Other",
            vec![
                ("custom", json!(false)),
                ("parent", json!(resolved_parent_urn)),
                ("inputs", json!({"value": "resolved"})),
            ],
        ),
    ]);
    let resolved_export =
        parse_pulumi_export(&resolved_parent_bytes).map_err(|error| error.to_string())?;
    let resolved_resource = resolved_export
        .by_urn(ambiguous_boundary)
        .ok_or("missing resolved-parent component resource")?;
    check_equal(resolved_resource.resource_type(), "Other")?;
    let resolved_previews =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&resolved_parent_bytes))
            .map_err(|error| error.to_string())?;
    let resolved_preview = resolved_previews
        .iter()
        .find(|preview| preview.declaration_id() == ambiguous_boundary)
        .ok_or("missing resolved-parent component preview")?;
    check_equal(resolved_preview.configuration().resource_type(), "Other")?;
    check_true(
        matches!(
            resolved_preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "resolved"
        ),
        "resolved-parent preview did not preserve its input",
    )?;

    let earlier_split = "urn:pulumi:dev::proj::Group::x$aws:m:T::";
    let parsed_earlier_split =
        PulumiUrn::parse(earlier_split).map_err(|error| error.to_string())?;
    let earlier_split_export =
        parse_resource_fields(earlier_split, "Group", vec![("custom", json!(false))])
            .map_err(|error| error.to_string())?;
    let earlier_split_resource = earlier_split_export
        .by_urn(earlier_split)
        .ok_or("missing earlier-split component resource")?;
    check_equal(parsed_earlier_split.key(), earlier_split)?;
    check_equal(earlier_split_resource.urn(), &parsed_earlier_split)?;
    check_equal(earlier_split_resource.resource_type(), "Group")?;

    let mismatched_component = "urn:pulumi:dev::proj::Group::logs$blue::daily";
    check_true(
        PulumiUrn::parse(mismatched_component).is_ok(),
        "valid component URN rejected before type matching",
    )?;
    check_equal(
        parse_resource_fields(
            mismatched_component,
            "Other",
            vec![("custom", json!(false))],
        ),
        Err(PulumiError::InvalidType),
    )?;

    for (name_len, accepted) in [(256, true), (257, false)] {
        let name = "n".repeat(name_len);
        let urn = format!("urn:pulumi:dev::proj::Group::Parent$Group::{name}");
        if accepted {
            let parsed_parsed = PulumiUrn::parse(&urn).map_err(|error| error.to_string())?;
            check_equal(parsed_parsed.key(), urn.as_str())?;
            let parsed_export =
                parse_resource_fields(&urn, "Group", vec![("custom", json!(false))])
                    .map_err(|error| error.to_string())?;
            let next_resource = parsed_export
                .by_urn(&urn)
                .ok_or("missing boundary component resource")?;
            check_equal(next_resource.urn().key(), urn.as_str())?;
            check_equal(next_resource.resource_type(), "Group")?;
        } else {
            check_equal(PulumiUrn::parse(&urn), Err(PulumiError::InvalidUrn))?;
            check_equal(
                parse_resource_fields(&urn, "Group", vec![("custom", json!(false))]),
                Err(PulumiError::InvalidUrn),
            )?;
        }
    }
    Ok(())
}

proptest! {
    #[test]
    fn valid_components_produce_stable_urn_key(
        stack in "[a-zA-Z0-9_-]{1,32}",
        project in "[a-zA-Z0-9_-]{1,32}",
        name in "[a-zA-Z0-9_-]{1,64}",
    ) {
        let urn = format!("urn:pulumi:{stack}::{project}::aws:s3/bucket:Bucket::{name}");
        let parsed = PulumiUrn::parse(&urn);
        prop_assert!(parsed.is_ok());
        let Ok(resolved_parsed) = parsed else {
            return Ok(());
        };
        prop_assert_eq!(resolved_parsed.as_str(), urn.as_str());
        prop_assert_eq!(resolved_parsed.key(), urn.as_str());
        let export = parse_pulumi_export(&export_bytes(vec![resource_object(
            &urn,
            RESOURCE_TYPE,
            vec![],
        )]));
        prop_assert!(export.is_ok());
        let Ok(resolved_export_2) = export else {
            return Ok(());
        };
        prop_assert_eq!(resolved_export_2.resources().len(), 1);
        let Some(resource) = resolved_export_2.resources().first() else {
            return Ok(());
        };
        let expected_stack = format!("{stack}::{project}");
        prop_assert_eq!(resolved_export_2.stack().map(|s| s.as_str()), Some(expected_stack.as_str()));
        prop_assert_eq!(resource.urn().key(), urn.as_str());
    }

    #[test]
    fn generated_versions_other_than_three_and_four_fail(version in 0_i64..1000) {
        prop_assume!(version != 3 && version != 4);
        let bytes = json!({"version": version, "deployment": {"resources": []}})
            .to_string()
            .into_bytes();
        prop_assert_eq!(
            parse_pulumi_export(&bytes),
            Err(PulumiError::UnsupportedVersion(version))
        );
    }

    #[test]
    fn generated_optional_id_and_null_provider_preserve_declaration(
        id in "[A-Za-z0-9_-]{1,64}",
    ) {
        let export = parse_resource_fields(
            URN,
            RESOURCE_TYPE,
            vec![("id", json!(id)), ("provider", Value::Null)],
        );
        prop_assert!(export.is_ok());
        let Ok(resolved_export_2) = export else {
            return Ok(());
        };
        prop_assert_eq!(resolved_export_2.resources().len(), 1);
        let Some(resource) = resolved_export_2.resources().first() else {
            return Ok(());
        };
        prop_assert_eq!(resource.id(), Some(id.as_str()));
        prop_assert_eq!(resource.provider().map(|provider| provider.as_str()), None);
    }

    #[test]
    fn generated_logical_names_cannot_spoof_resource_types(
        head in "[A-Za-z0-9_-]{1,24}",
        tail in "[A-Za-z0-9_ -]{1,24}",
        nested in any::<bool>(),
        empty_module in any::<bool>(),
        embedded_separator in any::<bool>(),
    ) {
        let parent = if nested { "app:infra:Component$" } else { "" };
        let resource_type = if empty_module { "aws::BucketObject" } else { RESOURCE_TYPE };
        let separator = if embedded_separator { "::" } else { "" };
        let urn = format!(
            "urn:pulumi:dev::proj::{parent}{resource_type}::{head}{separator}${SPOOFED_TYPE}::{tail}"
        );
        let parsed = PulumiUrn::parse(&urn);
        prop_assert_eq!(parsed.as_ref().map(PulumiUrn::key), Ok(urn.as_str()));
        let export = parse_resource_fields(&urn, resource_type, vec![]);
        prop_assert_eq!(
            export.as_ref().map(|item_export| item_export.by_urn(&urn).map(|resource| (
                resource.urn().key(),
                resource.resource_type(),
            ))),
            Ok(Some((urn.as_str(), resource_type)))
        );
        prop_assert_eq!(
            parse_resource_fields(&urn, SPOOFED_TYPE, vec![]),
            Err(PulumiError::InvalidType)
        );
    }

    #[test]
    fn generated_correctly_prefixed_malformed_urn_boundaries_reject(
        stack in "[a-zA-Z0-9_-]{1,32}",
        project in "[a-zA-Z0-9_-]{1,32}",
        component_type in "[A-Za-z][A-Za-z0-9_]{0,15}",
        name in "[A-Za-z0-9_-]{1,24}",
    ) {
        let malformed_custom_type = format!("{RESOURCE_TYPE}:Extra");
        let cases = [
            (
                format!("urn:pulumi:{stack}::{project}::{RESOURCE_TYPE}::"),
                RESOURCE_TYPE,
                false,
            ),
            (
                format!("urn:pulumi:{stack}::{project}::{component_type}::"),
                component_type.as_str(),
                true,
            ),
            (
                format!("urn:pulumi:{stack}::{project}::{malformed_custom_type}::{name}"),
                malformed_custom_type.as_str(),
                false,
            ),
        ];
        for (urn, resource_type, component) in cases {
            prop_assert_eq!(PulumiUrn::parse(&urn), Err(PulumiError::InvalidUrn), "{}", urn);
            let fields = if component {
                vec![("custom", json!(false))]
            } else {
                vec![]
            };
            prop_assert_eq!(
                parse_resource_fields(&urn, resource_type, fields),
                Err(PulumiError::InvalidUrn),
                "{}",
                urn
            );
        }
    }

    #[test]
    fn generated_malformed_qualified_types_reject(
        token in "[A-Za-z][A-Za-z0-9_]{0,15}",
        name in "[A-Za-z0-9_-]{1,24}",
    ) {
        let alias = format!("app:{token}");
        let parent = format!("urn:pulumi:dev::proj::{alias}::parent");
        let child = format!("urn:pulumi:dev::proj::{alias}${RESOURCE_TYPE}::{name}");
        let constructed = PulumiUrn::parse(&child);
        prop_assert_eq!(constructed.as_ref().map(PulumiUrn::key).ok(), Some(child.as_str()));
        prop_assert_eq!(parse_resource_fields(&child, RESOURCE_TYPE, vec![]), Err(PulumiError::InvalidUrn));
        let bytes = export_bytes(vec![
            resource_object(&parent, &alias, vec![("custom", json!(false))]),
            resource_object(&child, RESOURCE_TYPE, vec![("custom", json!(true)), ("parent", json!(parent))]),
        ]);
        let parsed = parse_pulumi_export(&bytes);
        prop_assert_eq!(
            parsed.as_ref().ok().and_then(|export| export.by_urn(&child)).map(|row| row.resource_type()),
            Some(RESOURCE_TYPE),
        );
        for ancestor in [
            format!(":{token}:Parent"),
            format!("app:{token}:"),
            format!("app:{token}:Parent:Extra"),
        ] {
            let urn = format!("urn:pulumi:dev::proj::{ancestor}${RESOURCE_TYPE}::{name}");
            prop_assert_eq!(PulumiUrn::parse(&urn), Err(PulumiError::InvalidUrn), "{}", urn);
            prop_assert_eq!(
                parse_resource_fields(&urn, RESOURCE_TYPE, vec![]),
                Err(PulumiError::InvalidUrn),
                "{}",
                urn
            );
        }
    }
}

#[test]
fn urn_parser_rejects_boundaries_and_accepts_exact() -> Result<(), String> {
    let valid = PulumiUrn::parse(URN).map_err(|error| error.to_string())?;
    let provider_reference =
        PulumiProviderReference::parse(PROVIDER_REF).map_err(|error| error.to_string())?;
    check_equal(provider_reference.as_str(), PROVIDER_REF)?;
    let provider_like_urn = PulumiUrn::parse(PROVIDER_REF).map_err(|error| error.to_string())?;
    check_equal(provider_like_urn.as_str(), PROVIDER_REF)?;
    check_equal(valid.as_str(), URN)?;
    check_equal(PulumiUrn::parse(""), Err(PulumiError::InvalidUrn))?;
    check_equal(
        PulumiUrn::parse("urn:pulumi:dev::proj::aws:s3/bucket:Bucket"),
        Err(PulumiError::InvalidUrn),
    )?;
    let qualified_name = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b::extra";
    let parsed = PulumiUrn::parse(qualified_name).map_err(|error| error.to_string())?;
    check_equal(parsed.as_str(), qualified_name)?;
    check_equal(parsed.key(), qualified_name)?;
    let spaced_name = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::access logs::daily";
    let parsed_spaced = PulumiUrn::parse(spaced_name).map_err(|error| error.to_string())?;
    check_equal(parsed_spaced.as_str(), spaced_name)?;
    check_equal(parsed_spaced.key(), spaced_name)?;
    Ok(())
}
