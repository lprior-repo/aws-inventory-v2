#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::iac::declared_config::{
    DeclaredConfigPreviewError, DeclaredConfigPreviewInput, DeclaredPropertyValue, DeclaredValue,
    preview_declared_configurations,
};
use inventory_assessment::iac::pulumi_export::{
    PulumiError, PulumiExport, PulumiProviderReference, PulumiUrn, parse_pulumi_export,
};
use serde_json::{Map, Value, json};
use std::fmt::Debug;

#[path = "aii09/node_budget.rs"]
mod node_budget;
#[path = "aii09/schema.rs"]
mod schema;
#[path = "aii09/urns.rs"]
mod urns;

const URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b";
const RESOURCE_TYPE: &str = "aws:s3/bucket:Bucket";
const SPOOFED_TYPE: &str = "aws:sns/topic:Topic";
const TYPE_SPOOF_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::x$aws:sns/topic:Topic::b";
const PROVIDER_URN: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::default";
const PROVIDER_REF: &str =
    "urn:pulumi:dev::proj::pulumi:providers:aws::default::9c230ca8-6029-4ab1-b1c9-bc18cd8fa214";
const QUALIFIED_PROVIDER_REF: &str =
    "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws::west::provider-id";

fn check_equal<T: Debug + PartialEq>(left: T, right: T) -> Result<(), String> {
    if left == right {
        Ok(())
    } else {
        Err(format!("{left:?} != {right:?}"))
    }
}

fn check_true(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}

fn omitted_empty_resources_export() -> &'static [u8] {
    br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"}}}"#
}

fn valid_export() -> Vec<u8> {
    format!(
        r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{URN}","type":"aws:s3/bucket:Bucket","id":"bucket-1","provider":"{PROVIDER_REF}","inputs":{{"secret":"do-not-store"}},"outputs":{{"arn":"do-not-store"}}}}]}}}}"#
    )
    .into_bytes()
}

fn valid_v4_export() -> Vec<u8> {
    format!(
        r#"{{"version":4,"features":["taint"],"deployment":{{"manifest":{{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"}},"resources":[{{"urn":"{URN}","type":"aws:s3/bucket:Bucket","id":"bucket-1","taint":true,"provider":"{PROVIDER_REF}"}}]}}}}"#
    )
    .into_bytes()
}

const COMPONENT: &str = "urn:pulumi:dev::proj::app:infra:Component::group";
const CHILD: &str = "urn:pulumi:dev::proj::app:infra:Component$aws:s3/bucket:Bucket::child";

fn qualified_provider_ref_export() -> Vec<u8> {
    export_bytes(vec![
        resource_object(COMPONENT, "app:infra:Component", vec![]),
        resource_object(
            "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws::west",
            "pulumi:providers:aws",
            vec![("parent", json!(COMPONENT)), ("id", json!("provider-id"))],
        ),
        resource_object(
            CHILD,
            RESOURCE_TYPE,
            vec![
                ("parent", json!(COMPONENT)),
                ("provider", json!(QUALIFIED_PROVIDER_REF)),
            ],
        ),
    ])
}

fn provider_ref_export() -> Vec<u8> {
    format!(
        r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{URN}","type":"aws:s3/bucket:Bucket","id":"bucket-1","provider":"{PROVIDER_REF}"}}]}}}}"#
    )
    .into_bytes()
}

fn resource_object(urn: &str, resource_type: &str, fields: Vec<(&str, Value)>) -> Value {
    let mut object = Map::new();
    object.insert("urn".to_owned(), Value::String(urn.to_owned()));
    object.insert("type".to_owned(), Value::String(resource_type.to_owned()));
    for (key, value) in fields {
        object.insert(key.to_owned(), value);
    }
    Value::Object(object)
}

fn export_bytes(resources: Vec<Value>) -> Vec<u8> {
    json!({"version": 3, "deployment": {"resources": resources}})
        .to_string()
        .into_bytes()
}

fn v4_export_bytes(resources: Vec<Value>) -> Vec<u8> {
    json!({"version": 4, "features": ["replaceWith"], "deployment": {"resources": resources}})
        .to_string()
        .into_bytes()
}

fn parse_resource_fields(
    urn: &str,
    resource_type: &str,
    fields: Vec<(&str, Value)>,
) -> Result<PulumiExport, PulumiError> {
    parse_pulumi_export(&export_bytes(vec![resource_object(
        urn,
        resource_type,
        fields,
    )]))
}

fn resource_count_field(
    urn: &str,
    resource_type: &str,
    field: &str,
    value: Value,
) -> Result<usize, PulumiError> {
    parse_resource_fields(urn, resource_type, vec![(field, value)])
        .map(|export| export.resources().len())
}

#[test]
fn valid_export_has_stable_exact_declarations() -> Result<(), String> {
    let export = parse_pulumi_export(&valid_export()).map_err(|error| error.to_string())?;
    check_equal(
        export.stack().map(|stack| stack.as_str()),
        Some("dev::proj"),
    )?;
    check_equal(export.resources().len(), 1)?;
    check_equal(export.declarations().count(), 1)?;
    let resource = export
        .resources()
        .first()
        .ok_or_else(|| "missing parsed resource".to_owned())?;
    check_equal(resource.urn().as_str(), URN)?;
    check_equal(resource.urn().key(), URN)?;
    check_equal(resource.resource_type(), RESOURCE_TYPE)?;
    check_equal(resource.id(), Some("bucket-1"))?;
    check_equal(
        resource.provider().map(|provider| provider.as_str()),
        Some(PROVIDER_REF),
    )?;
    check_equal(export.by_urn(URN), Some(resource))?;
    check_true(
        export
            .by_urn("urn:pulumi:dev::proj::aws:s3/bucket:Bucket::other")
            .is_none(),
        "unexpected declaration for unknown URN",
    )?;
    let rendered = format!("{export:?}");
    check_true(
        !rendered.contains("do-not-store"),
        "output leaked into declaration debug output",
    )?;
    check_true(
        !rendered.contains("SI_SECRET_SECRET"),
        "input secret leaked into declaration debug output",
    )?;
    Ok(())
}

#[test]
fn provider_reference_constructor_requires_a_final_id() -> Result<(), String> {
    let provider =
        PulumiProviderReference::parse(PROVIDER_REF).map_err(|error| error.to_string())?;
    check_equal(provider.as_str(), PROVIDER_REF)?;
    check_true(
        PulumiUrn::parse(PROVIDER_URN).is_ok(),
        "bare provider URN must remain a URN",
    )?;
    for provider_without_id in [
        PROVIDER_URN,
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::id::",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default",
        URN,
    ] {
        check_equal(
            PulumiProviderReference::parse(provider_without_id),
            Err(PulumiError::InvalidProvider),
        )?;
    }
    for provider_with_qualified_name in [
        "urn:pulumi:dev::proj::pulumi:providers:aws::west::blue::provider-id",
        "urn:pulumi:dev::proj::pulumi:providers:aws::west::blue::provider-id::extra",
        "urn:pulumi:dev::proj::pulumi:providers:aws::west::access logs::blue::provider-id",
        "urn:pulumi:dev::proj::pulumi:providers:aws::west::id with space",
        "urn:pulumi:dev::proj::pulumi:providers:aws::west::blue::id::with::separators",
    ] {
        let parsed = PulumiProviderReference::parse(provider_with_qualified_name)
            .map_err(|error| error.to_string())?;
        check_equal(parsed.as_str(), provider_with_qualified_name)?;
    }
    Ok(())
}

#[test]
fn v4_aws_resource_projection_accepts_supported_features() -> Result<(), String> {
    let export = parse_pulumi_export(&valid_v4_export()).map_err(|error| error.to_string())?;
    check_equal(export.resources().len(), 1)?;
    let resource = export.resources().first().ok_or("missing v4 resource")?;
    check_equal(resource.urn().as_str(), URN)?;
    check_equal(resource.resource_type(), RESOURCE_TYPE)?;
    check_equal(resource.id(), Some("bucket-1"))?;
    check_equal(
        resource.provider().map(|provider| provider.as_str()),
        Some(PROVIDER_REF),
    )?;
    check_equal(export.by_urn(URN), Some(resource))?;
    Ok(())
}

#[test]
fn unsupported_v4_features_reject() -> Result<(), String> {
    check_equal(
        parse_pulumi_export(
            br#"{"version":4,"features":["futureFeature"],"deployment":{"resources":[]}}"#,
        ),
        Err(PulumiError::UnsupportedFeature),
    )?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":4,"features":["taint","futureFeature"],"deployment":null}"#,
        ),
        Err(PulumiError::UnsupportedFeature),
    )?;
    for document in [
        br#"{"version":4,"features":"taint","deployment":{"resources":[]}}"#.as_slice(),
        br#"{"version":4,"features":[7],"deployment":{"resources":[]}}"#.as_slice(),
        br#"{"version":4,"features":"taint","deployment":null}"#.as_slice(),
        br#"{"version":4,"features":[7],"deployment":null}"#.as_slice(),
    ] {
        check_equal(
            parse_pulumi_export(document),
            Err(PulumiError::MalformedExport),
        )?;
    }
    Ok(())
}

#[test]
fn component_and_child_urns_preserve_embedded_separators() -> Result<(), String> {
    for key in [
        "urn:pulumi:dev::proj::app::Parent$Group::logs::blue",
        "urn:pulumi:dev::proj::Group::logs $blue::daily",
    ] {
        let export = component_export(key, "Group").map_err(|error| error.to_string())?;
        let component = export.by_urn(key).ok_or("missing component")?;
        check_equal(component.urn().key(), key)?;
        check_equal(PulumiUrn::parse(key).as_ref().ok(), Some(component.urn()))?;
    }
    let component_type = "Group";
    let component_urn = "urn:pulumi:dev::proj::Group::logs::blue";
    let child_urn = "urn:pulumi:dev::proj::Group$aws:s3/bucket:Bucket::logs::blue";
    let export = parse_pulumi_export(&export_bytes(vec![
        resource_object(
            component_urn,
            component_type,
            vec![("custom", json!(false))],
        ),
        resource_object(
            child_urn,
            RESOURCE_TYPE,
            vec![("id", json!("bucket-logs")), ("custom", json!(true))],
        ),
    ]))
    .map_err(|error| error.to_string())?;
    check_equal(export.resources().len(), 2)?;
    let component = export.by_urn(component_urn).ok_or("missing component")?;
    let child = export.by_urn(child_urn).ok_or("missing AWS child")?;
    check_equal(component.urn().as_str(), component_urn)?;
    check_equal(component.resource_type(), component_type)?;
    check_equal(child.urn().as_str(), child_urn)?;
    check_equal(child.resource_type(), RESOURCE_TYPE)?;
    check_equal(child.id(), Some("bucket-logs"))?;
    Ok(())
}

fn component_export(
    urn: &str,
    resource_type: &str,
) -> Result<inventory_assessment::iac::pulumi_export::PulumiExport, PulumiError> {
    if !urn.starts_with("urn:pulumi:dev::proj::app::Parent$") {
        return parse_resource_fields(urn, resource_type, vec![("custom", json!(false))]);
    }
    let parent = "urn:pulumi:dev::proj::app::Parent::root";
    parse_pulumi_export(&export_bytes(vec![
        resource_object(
            urn,
            resource_type,
            vec![("custom", json!(false)), ("parent", json!(parent))],
        ),
        resource_object(parent, "app::Parent", vec![("custom", json!(false))]),
    ]))
}

#[test]
fn component_urn_boundary_preserves_dollar_and_double_colon_in_name() -> Result<(), String> {
    for (urn, resource_type, wrong_type) in [
        (
            "urn:pulumi:dev::proj::Group::logs$blue::daily",
            "Group",
            "Other",
        ),
        (
            "urn:pulumi:dev::proj::app::Parent$Group::logs$blue::daily",
            "Group",
            "app::Parent",
        ),
        (
            "urn:pulumi:dev::proj::app::Group::child",
            "app::Group",
            "app::GroupX",
        ),
        (
            "urn:pulumi:dev::proj::app::Group::logs$blue::daily",
            "app::Group",
            "app::Other",
        ),
        (
            "urn:pulumi:dev::proj::app::Parent$app::Group::logs$blue::daily",
            "app::Group",
            "app::Parent",
        ),
    ] {
        let export =
            component_export(urn, resource_type).map_err(|error| format!("{urn}: {error}"))?;
        check_equal(
            export.stack().map(|stack| stack.as_str()),
            Some("dev::proj"),
        )?;
        let resource = export.by_urn(urn).ok_or("missing component")?;
        check_equal(resource.urn().as_str(), urn)?;
        check_equal(resource.urn().key(), urn)?;
        check_equal(resource.resource_type(), resource_type)?;
        check_equal(resource.id(), None)?;
        check_equal(resource.provider(), None)?;
        let mut declarations = export.declarations();
        check_equal(declarations.next(), Some(resource))?;
        if urn.starts_with("urn:pulumi:dev::proj::app::Parent$") {
            check_equal(
                declarations.next().map(|row| row.resource_type()),
                Some("app::Parent"),
            )?;
            check_equal(
                component_export(urn, wrong_type),
                Err(PulumiError::InvalidUrn),
            )?;
            check_equal(
                parse_resource_fields(urn, resource_type, vec![("custom", json!(false))]),
                Err(PulumiError::InvalidType),
            )?;
        } else {
            check_equal(
                component_export(urn, wrong_type),
                Err(PulumiError::InvalidType),
            )?;
        }
        check_equal(declarations.next(), None)?;
    }
    for missing_name_delimiter in [
        "urn:pulumi:dev::proj::app::Group",
        "urn:pulumi:dev::proj::app::Group::",
    ] {
        check_equal(
            parse_resource_fields(
                missing_name_delimiter,
                "app::Group",
                vec![("custom", json!(false))],
            ),
            Err(PulumiError::InvalidUrn),
        )?;
    }
    Ok(())
}

#[test]
fn qualified_provider_reference_leaf_is_preserved() -> Result<(), String> {
    let provider = PulumiProviderReference::parse(QUALIFIED_PROVIDER_REF)
        .map_err(|error| error.to_string())?;
    check_equal(provider.as_str(), QUALIFIED_PROVIDER_REF)?;
    let export =
        parse_pulumi_export(&qualified_provider_ref_export()).map_err(|error| error.to_string())?;
    check_equal(export.resources().len(), 3)?;
    let resource = export.by_urn(CHILD).ok_or("missing child resource")?;
    check_equal(
        resource.urn().key(),
        "urn:pulumi:dev::proj::app:infra:Component$aws:s3/bucket:Bucket::child",
    )?;
    check_equal(
        resource
            .provider()
            .map(|item_provider| item_provider.as_str()),
        Some(QUALIFIED_PROVIDER_REF),
    )?;
    Ok(())
}
#[test]
fn actual_provider_reference_with_uuid_suffix_is_preserved() -> Result<(), String> {
    let export = parse_pulumi_export(&provider_ref_export()).map_err(|error| error.to_string())?;
    let parsed_urn = PulumiUrn::parse(PROVIDER_REF).map_err(|error| error.to_string())?;
    check_equal(parsed_urn.as_str(), PROVIDER_REF)?;
    let parsed_provider =
        PulumiProviderReference::parse(PROVIDER_REF).map_err(|error| error.to_string())?;
    check_equal(parsed_provider.as_str(), PROVIDER_REF)?;
    check_equal(export.resources().len(), 1)?;
    let resource = export
        .resources()
        .first()
        .ok_or_else(|| "missing parsed resource".to_owned())?;
    check_equal(
        resource.provider().map(|provider| provider.as_str()),
        Some(PROVIDER_REF),
    )?;
    check_equal(resource.urn().key(), URN)?;
    Ok(())
}

#[test]
fn provider_resource_and_reference_preserve_leading_colon_in_name() -> Result<(), String> {
    let provider_type = "pulumi:providers:aws";
    for (urn, reference) in [
        (
            "urn:pulumi:dev::proj::pulumi:providers:aws:::west",
            "urn:pulumi:dev::proj::pulumi:providers:aws:::west::id",
        ),
        (
            "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws:::west",
            "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws:::west::id",
        ),
    ] {
        let parsed_urn = PulumiUrn::parse(urn).map_err(|error| format!("{urn}: {error}"))?;
        check_equal(parsed_urn.key(), urn)?;
        let parsed_reference = PulumiProviderReference::parse(reference)
            .map_err(|error| format!("{reference}: {error}"))?;
        check_equal(parsed_reference.as_str(), reference)?;
        let mut fields = vec![("id", json!("id"))];
        let nested = urn.contains('$');
        if nested {
            fields.push(("parent", json!(COMPONENT)));
        }
        let mut rows = vec![
            resource_object(urn, provider_type, fields),
            resource_object(URN, RESOURCE_TYPE, vec![("provider", json!(reference))]),
        ];
        if nested {
            rows.push(resource_object(COMPONENT, "app:infra:Component", vec![]));
        }
        let bytes = export_bytes(rows);
        let export =
            parse_pulumi_export(&bytes).map_err(|error| format!("{reference}: {error}"))?;
        let provider = export.by_urn(urn).ok_or("missing provider declaration")?;
        check_equal(provider.urn(), &parsed_urn)?;
        check_equal(provider.resource_type(), provider_type)?;
        check_equal(provider.id(), Some("id"))?;
        let consumer = export.by_urn(URN).ok_or("missing consumer declaration")?;
        check_equal(consumer.provider(), Some(&parsed_reference))?;
        check_true(
            export
                .declarations()
                .map(|row| row.urn().key())
                .eq([urn, URN].into_iter().chain(nested.then_some(COMPONENT))),
            "expected the provider and consumer declarations in export order",
        )?;
    }
    Ok(())
}

#[test]
fn provider_resource_and_reference_reject_malformed_base_urns() {
    let unbound = "urn:pulumi:dev::proj::app:Component$pulumi:providers:aws:::west";
    assert_eq!(
        PulumiUrn::parse(unbound).as_ref().map(PulumiUrn::key),
        Ok(unbound)
    );
    assert_eq!(
        parse_resource_fields(unbound, "pulumi:providers:aws", vec![]),
        Err(PulumiError::InvalidUrn)
    );
    assert_eq!(
        PulumiProviderReference::parse(&format!("{unbound}::id")),
        Err(PulumiError::InvalidProvider)
    );
    for urn in [
        "urn:pulumi:dev::proj::pulumi:providers:aws::",
        "urn:pulumi:dev::proj::pulumi:providers:aws:::west\n",
        "urn:pulumi:dev::proj:::$pulumi:providers:aws::west",
        "urn:pulumi:dev::proj::app:Component:$pulumi:providers:aws:::west",
    ] {
        assert_eq!(
            PulumiUrn::parse(urn),
            Err(PulumiError::InvalidUrn),
            "{urn:?}",
        );
        assert_eq!(
            parse_resource_fields(urn, "pulumi:providers:aws", vec![]),
            Err(PulumiError::InvalidUrn),
            "{urn:?}",
        );
        let reference = format!("{urn}::id");
        assert_eq!(
            PulumiProviderReference::parse(&reference),
            Err(PulumiError::InvalidProvider),
            "{reference:?}",
        );
        assert_eq!(
            parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(reference))]),
            Err(PulumiError::InvalidProvider),
            "{reference:?}",
        );
    }
}

#[test]
fn invalid_provider_references_reject() -> Result<(), String> {
    for provider in [
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b::provider-id",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::bad\nid",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::bad\u{7f}id",
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::id\tid",
        "urn:pulumi:dev::proj::app:infra:Component$aws:s3/bucket:Bucket::child::provider-id",
        "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:::west::provider-id",
        "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws:extra::west::provider-id",
        "urn:pulumi:dev::proj::pulumi:providers:aws:::west",
        "urn:pulumi:dev::proj::pulumi:providers:aws:::west::",
        "urn:pulumi:dev::proj::pulumi:providers:aws::",
        "urn:pulumi:dev ::proj::pulumi:providers:aws::default::provider-id",
        "urn:pulumi:prod::proj::pulumi:providers:aws::default::provider-id",
        "urn:pulumi:dev::other::pulumi:providers:aws::default::provider-id",
        "urn:pulumi:dev::other::pulumi:providers:aws::default::9c230ca8-6029-4ab1-b1c9-bc18cd8fa214",
        "urn:pulumi:prod::proj::pulumi:providers:aws::default::9c230ca8-6029-4ab1-b1c9-bc18cd8fa214",
    ] {
        let bytes = export_bytes(vec![resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("provider", json!(provider))],
        )]);
        let expected = if provider.starts_with("urn:pulumi:prod::")
            || provider.starts_with("urn:pulumi:dev::other::")
        {
            PulumiError::InconsistentStack
        } else {
            PulumiError::InvalidProvider
        };
        check_equal(parse_pulumi_export(&bytes), Err(expected))?;
    }
    Ok(())
}

#[test]
fn provider_reference_rejects_a_provider_type_in_the_logical_name() -> Result<(), String> {
    let spoofed =
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::x$pulumi:providers:aws::west::provider-id";
    let urn = PulumiUrn::parse(spoofed).map_err(|error| error.to_string())?;
    check_equal(urn.key(), spoofed)?;
    check_equal(
        PulumiProviderReference::parse(spoofed),
        Err(PulumiError::InvalidProvider),
    )?;
    check_equal(
        parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(spoofed))]),
        Err(PulumiError::InvalidProvider),
    )
}

#[test]
fn repeated_parse_is_stable() -> Result<(), String> {
    let bytes = export_bytes(vec![
        resource_object(
            "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::other",
            RESOURCE_TYPE,
            vec![("id", json!("second"))],
        ),
        resource_object(URN, RESOURCE_TYPE, vec![("id", json!("first"))]),
    ]);
    let first = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
    let second = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
    check_equal(&first, &second)?;
    check_equal(first.by_urn(URN), second.by_urn(URN))?;
    check_true(
        first.declarations().eq(first.resources()),
        "declaration order changed",
    )?;
    check_equal(
        first
            .resources()
            .iter()
            .map(|resource| resource.urn().as_str())
            .collect::<Vec<_>>(),
        vec!["urn:pulumi:dev::proj::aws:s3/bucket:Bucket::other", URN],
    )?;
    check_equal(
        first.by_urn(URN).and_then(|resource| resource.id()),
        Some("first"),
    )?;
    check_equal(
        first
            .by_urn("urn:pulumi:dev::proj::aws:s3/bucket:Bucket::other")
            .and_then(|resource| resource.id()),
        Some("second"),
    )?;
    Ok(())
}

#[test]
fn malformed_after_valid_fails_without_stale_result() -> Result<(), String> {
    let good = parse_pulumi_export(&valid_export()).map_err(|error| error.to_string())?;
    check_equal(good.resources().len(), 1)?;
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"manifest":{"time":"not-a-date","magic":"","version":"v3.0.0"}}}"#,
        ),
        Err(PulumiError::MalformedExport),
    )?;
    for (urn, resource_type, expected) in [
        (
            "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::broken",
            "not a type",
            PulumiError::InvalidType,
        ),
        (TYPE_SPOOF_URN, SPOOFED_TYPE, PulumiError::InvalidType),
        (
            "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::",
            RESOURCE_TYPE,
            PulumiError::InvalidUrn,
        ),
    ] {
        let valid_then_invalid_row = export_bytes(vec![
            resource_object(URN, RESOURCE_TYPE, vec![("id", json!("staged"))]),
            resource_object(urn, resource_type, vec![]),
        ]);
        check_equal(parse_pulumi_export(&valid_then_invalid_row), Err(expected))?;
    }
    check_equal(
        parse_pulumi_export(b"{not json"),
        Err(PulumiError::MalformedExport),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":99,"deployment":{"resources":[]}}"#),
        Err(PulumiError::UnsupportedVersion(99)),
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
    check_equal(good.resources().len(), 1)?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{},"resources":[]}}"#),
        Err(PulumiError::MalformedExport),
    )?;
    Ok(())
}

#[test]
fn omitted_resources_requires_the_export_manifest() -> Result<(), String> {
    let offset_manifest_export = br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T03:30:00.123456789+03:30","magic":"","version":"v3.0.0"}}}"#;
    check_equal(
        parse_pulumi_export(offset_manifest_export).map(|export| export.resources().len()),
        Ok(0),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{}}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":null}}"#),
        Err(PulumiError::MalformedExport),
    )?;
    check_equal(
        parse_pulumi_export(omitted_empty_resources_export())
            .map(|export| export.resources().len()),
        Ok(0),
    )?;
    for time in [
        "2024-02-29T00:00:00Z",
        "2026-12-16T00:00:59Z",
        "2026-12-16T03:30:00.123456789+03:30",
    ] {
        let bytes = format!(
            r#"{{"version":3,"deployment":{{"manifest":{{"time":"{time}","magic":"","version":"v3.0.0"}}}}}}"#
        );
        check_equal(
            parse_pulumi_export(bytes.as_bytes()).map(|export| export.resources().len()),
            Ok(0),
        )?;
    }
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"manifest":{"time":[],"magic":"","version":"v3.0.0"}}}"#,
        ),
        Err(PulumiError::MalformedExport),
    )?;
    Ok(())
}

#[test]
fn malformed_manifest_rejects_even_with_resources_array() -> Result<(), String> {
    for manifest in [
        r#"{}"#,
        r#"null"#,
        r#"[]"#,
        r#"{"time":"2026-12-16T00:00:00Z","magic":""}"#,
        r#"{"time":"not-a-date","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-13-16T00:00:00Z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-02-29T00:00:00Z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16T00:00:00+24:00","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16t00:00:00z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16T00:00:00z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16t00:00:00Z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16T00:00:60Z","magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16T00:00:00Z","version":"v3.0.0"}"#,
        r#"{"time":[],"magic":"","version":"v3.0.0"}"#,
        r#"{"time":"2026-12-16T00:00:00Z","magic":7,"version":"v3.0.0"}"#,
    ] {
        let bytes =
            format!(r#"{{"version":3,"deployment":{{"manifest":{manifest},"resources":[]}}}}"#);
        check_equal(
            parse_pulumi_export(bytes.as_bytes()),
            Err(PulumiError::MalformedExport),
        )?;
    }
    Ok(())
}

#[test]
fn integrity_errors_reject_empty_and_populated_exports() -> Result<(), String> {
    for resources in [
        Vec::new(),
        vec![resource_object(URN, RESOURCE_TYPE, vec![])],
    ] {
        let mut export = serde_json::from_slice::<Value>(&export_bytes(resources))
            .map_err(|error| error.to_string())?;
        let metadata = json!({"integrity_error": {"error": "missing dependency"}});
        export
            .get_mut("deployment")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| "missing deployment object".to_owned())?
            .insert("metadata".to_owned(), metadata);
        check_equal(
            parse_pulumi_export(export.to_string().as_bytes()),
            Err(PulumiError::IncompleteExport),
        )?;
    }
    Ok(())
}

#[test]
fn empty_resources_is_valid_empty_export() -> Result<(), String> {
    let export =
        parse_pulumi_export(omitted_empty_resources_export()).map_err(|error| error.to_string())?;
    check_true(export.resources().is_empty(), "expected empty resources")?;
    check_equal(export.declarations().count(), 0)?;
    check_equal(export.stack(), None)?;
    check_equal(
        export.by_urn(URN).map(|resource| resource.urn().as_str()),
        None,
    )?;
    Ok(())
}

#[test]
fn null_deployment_is_empty_but_absent_deployment_is_invalid() -> Result<(), String> {
    let export = parse_pulumi_export(br#"{"version":3,"deployment":null}"#)
        .map_err(|error| error.to_string())?;
    let v4_export = parse_pulumi_export(br#"{"version":4,"features":["taint"],"deployment":null}"#)
        .map_err(|error| error.to_string())?;
    check_equal(v4_export.stack(), None)?;
    check_true(
        v4_export.resources().is_empty(),
        "v4 null deployment has resources",
    )?;
    check_equal(v4_export.declarations().count(), 0)?;
    check_equal(export.stack(), None)?;
    check_true(
        export.resources().is_empty(),
        "null deployment has resources",
    )?;
    check_equal(export.declarations().count(), 0)?;
    check_equal(
        parse_pulumi_export(br#"{"version":3}"#),
        Err(PulumiError::MissingResources),
    )?;
    check_equal(
        parse_pulumi_export(br#"{"version":3,"deployment":[]}"#),
        Err(PulumiError::MissingResources),
    )?;
    Ok(())
}

#[test]
fn logical_names_preserve_spaces_and_embedded_separators() -> Result<(), String> {
    for urn in [
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::access logs::daily::blue",
        TYPE_SPOOF_URN,
    ] {
        let export = parse_resource_fields(urn, RESOURCE_TYPE, vec![("id", json!("object-1"))])
            .map_err(|error| error.to_string())?;
        let resource = export
            .by_urn(urn)
            .ok_or("missing exact logical-name match")?;
        check_equal(resource.urn().as_str(), urn)?;
        check_equal(resource.urn().key(), urn)?;
        check_equal(resource.resource_type(), RESOURCE_TYPE)?;
        check_equal(resource.id(), Some("object-1"))?;
    }
    Ok(())
}

#[test]
fn provider_reference_uses_final_separator_independently_of_urn_parsing() -> Result<(), String> {
    let provider = "urn:pulumi:dev::proj::pulumi:providers:aws::access logs::blue$aws:sns/topic:Topic::provider::id";
    let parsed_urn = PulumiUrn::parse(provider).map_err(|error| error.to_string())?;
    check_equal(parsed_urn.as_str(), provider)?;
    let parsed_provider =
        PulumiProviderReference::parse(provider).map_err(|error| error.to_string())?;
    check_equal(parsed_provider.as_str(), provider)?;
    let ambiguous_bare = "urn:pulumi:dev::proj::pulumi:providers:aws::access logs::blue";
    check_true(
        PulumiUrn::parse(ambiguous_bare).is_ok(),
        "bare provider URN rejected",
    )?;
    let provider_with_blue_id =
        PulumiProviderReference::parse(ambiguous_bare).map_err(|error| error.to_string())?;
    check_equal(provider_with_blue_id.as_str(), ambiguous_bare)?;
    for absent_or_empty_id in [
        "urn:pulumi:dev::proj::pulumi:providers:aws::access logs",
        "urn:pulumi:dev::proj::pulumi:providers:aws::access logs::",
    ] {
        check_equal(
            PulumiProviderReference::parse(absent_or_empty_id),
            Err(PulumiError::InvalidProvider),
        )?;
    }
    let ambiguous_export = parse_resource_fields(
        URN,
        RESOURCE_TYPE,
        vec![("provider", json!(ambiguous_bare))],
    )
    .map_err(|error| error.to_string())?;
    check_equal(
        ambiguous_export.stack().map(|stack| stack.as_str()),
        Some("dev::proj"),
    )?;
    check_equal(
        ambiguous_export
            .resources()
            .first()
            .and_then(|resource| resource.provider())
            .map(PulumiProviderReference::as_str),
        Some(ambiguous_bare),
    )?;
    let export = parse_resource_fields(URN, RESOURCE_TYPE, vec![("provider", json!(provider))])
        .map_err(|error| error.to_string())?;
    check_equal(
        export
            .resources()
            .first()
            .and_then(|resource| resource.provider())
            .map(PulumiProviderReference::as_str),
        Some(provider),
    )?;
    Ok(())
}

#[test]
fn aws_resource_ids_accept_4096_bytes_without_controls() -> Result<(), String> {
    let urn = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::object";
    let id = format!("my-bucket/{}", "x".repeat(4086));
    check_equal(id.len(), 4096)?;
    let export = parse_resource_fields(urn, RESOURCE_TYPE, vec![("id", json!(id.as_str()))])
        .map_err(|error| error.to_string())?;
    check_equal(
        export.by_urn(urn).and_then(|resource| resource.id()),
        Some(id.as_str()),
    )?;
    let overlong = format!("{id}x");
    check_equal(
        parse_resource_fields(urn, RESOURCE_TYPE, vec![("id", json!(overlong))])
            .map(|item_export| item_export.resources().len()),
        Err(PulumiError::InvalidId),
    )?;
    let controlled = format!("{}\u{7f}", &id[..id.len() - 1]);
    check_equal(
        parse_resource_fields(urn, RESOURCE_TYPE, vec![("id", json!(controlled))])
            .map(|item_export| item_export.resources().len()),
        Err(PulumiError::InvalidId),
    )?;
    Ok(())
}

#[test]
fn explicit_component_and_custom_type_grammars_are_distinct() -> Result<(), String> {
    let local_type = "1local_component";
    let local_urn = format!("urn:pulumi:dev::proj::{local_type}::component");
    let component = parse_resource_fields(&local_urn, local_type, vec![("custom", json!(false))])
        .map_err(|error| error.to_string())?;
    check_equal(component.resources().len(), 1)?;
    check_equal(
        component
            .resources()
            .first()
            .map(|resource| (resource.urn().key(), resource.resource_type())),
        Some((local_urn.as_str(), local_type)),
    )?;
    check_equal(
        parse_resource_fields(&local_urn, local_type, vec![("custom", json!(true))]),
        Err(PulumiError::InvalidType),
    )?;
    let custom_type = "aws::BucketObject";
    let custom_urn =
        format!("urn:pulumi:dev::proj::{custom_type}::550e8400-e29b-41d4-a716-446655440000");
    let custom = parse_resource_fields(&custom_urn, custom_type, vec![])
        .map_err(|error| error.to_string())?;
    check_equal(custom.resources().len(), 1)?;
    check_equal(
        custom
            .resources()
            .first()
            .map(|resource| resource.urn().as_str()),
        Some(custom_urn.as_str()),
    )?;
    Ok(())
}

#[test]
fn metadata_must_be_an_object_or_null() -> Result<(), String> {
    for metadata in ["[]", "\"invalid\"", "7", "true"] {
        let document =
            format!(r#"{{"version":3,"deployment":{{"resources":[],"metadata":{metadata}}}}}"#);
        check_equal(
            parse_pulumi_export(document.as_bytes()),
            Err(PulumiError::MalformedExport),
        )?;
    }
    let null_metadata =
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[],"metadata":null}}"#)
            .map_err(|error| error.to_string())?;
    check_true(
        null_metadata.resources().is_empty(),
        "null metadata changed empty export",
    )?;
    Ok(())
}

#[test]
fn preview_and_parser_ignore_unprojected_numbers_and_reject_malformed_dependencies()
-> Result<(), String> {
    let valid_control = br#"{
        "version": 3,
        "deployment": {
            "resources": [{
                "urn": "urn:pulumi:dev::proj::Group::control",
                "type": "Group",
                "custom": false,
                "dependencies": [],
                "propertyDependencies": {},
                "inputs": {"value": "accepted"}
            }],
            "metadata": {"n": 1.7976931348623157e308}
        }
    }"#;
    let assert_valid_control = || -> Result<(), String> {
        let export = parse_pulumi_export(valid_control).map_err(|error| error.to_string())?;
        check_equal(export.resources().len(), 1)?;
        let previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(valid_control))
                .map_err(|error| error.to_string())?;
        check_equal(previews.len(), 1)?;
        let preview = previews.first().ok_or("missing valid control preview")?;
        check_equal(
            preview.declaration_id(),
            "urn:pulumi:dev::proj::Group::control",
        )?;
        check_true(
            matches!(
                preview.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value))) if value == "accepted"
            ),
            "valid control preview lost its property",
        )
    };

    for metadata in [
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1e400}}}"#.as_slice(),
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1.7976931348623159e308}}}"#
            .as_slice(),
    ] {
        let export = parse_pulumi_export(metadata).map_err(|error| error.to_string())?;
        check_true(export.resources().is_empty(), "metadata became a resource")?;
        let previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(metadata))
                .map_err(|error| error.to_string())?;
        check_true(previews.is_empty(), "metadata became a declaration")?;
    }
    assert_valid_control()?;

    for (field, value) in [
        ("dependencies", json!(true)),
        ("propertyDependencies", json!(true)),
        ("propertyDependencies", json!({"value": true})),
    ] {
        let malformed = export_bytes(vec![resource_object(
            "urn:pulumi:dev::proj::Group::control",
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "rejected"})),
                (field, value),
            ],
        )]);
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
        assert_valid_control()?;
    }
    Ok(())
}

#[test]
fn public_preview_preserves_order_and_recovers_after_malformed_component() -> Result<(), String> {
    let first_urn = "urn:pulumi:dev::proj::Group::first";
    let second_urn = "urn:pulumi:dev::proj::app:Parent$Group::second";
    let ordered = export_bytes(vec![
        resource_object(
            first_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "first"})),
            ],
        ),
        resource_object(
            second_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "second"})),
            ],
        ),
    ]);
    let first = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&ordered))
        .map_err(|error| error.to_string())?;
    check_equal(first.len(), 2)?;
    check_equal(
        first
            .iter()
            .map(|preview| preview.declaration_id())
            .collect::<Vec<_>>(),
        vec![first_urn, second_urn],
    )?;
    for (preview, expected) in first.iter().zip(["first", "second"]) {
        check_equal(preview.configuration().resource_type(), "Group")?;
        check_true(
            matches!(
                preview.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == expected
            ),
            "preview properties were paired with the wrong resource",
        )?;
    }
    let repeated = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&ordered))
        .map_err(|error| error.to_string())?;
    check_equal(first, repeated)?;

    let malformed = export_bytes(vec![
        resource_object(first_urn, "Group", vec![("custom", json!(false))]),
        resource_object(
            "urn:pulumi:dev::proj::app::Group",
            "app::Group",
            vec![("custom", json!(false))],
        ),
    ]);
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&malformed)),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidUrn)),
    )?;

    let recovered_type = "1local_component";
    let recovered_urn = "urn:pulumi:dev::proj::1local_component::recovered";
    let recovered_bytes = export_bytes(vec![resource_object(
        recovered_urn,
        recovered_type,
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "recovered"})),
        ],
    )]);
    let recovered =
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&recovered_bytes))
            .map_err(|error| error.to_string())?;
    check_equal(recovered.len(), 1)?;
    let preview = recovered
        .first()
        .ok_or("missing recovered component preview")?;
    check_equal(preview.declaration_id(), recovered_urn)?;
    check_equal(preview.configuration().resource_type(), recovered_type)?;
    check_true(
        matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "recovered"
        ),
        "recovered preview did not contain its own property value",
    )?;

    let empty = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(
        omitted_empty_resources_export(),
    ))
    .map_err(|error| error.to_string())?;
    check_true(empty.is_empty(), "empty Pulumi export produced previews")
}

#[test]
fn public_preview_filters_deleted_duplicates_and_replays_without_shifting_live_rows()
-> Result<(), String> {
    let z_urn = "urn:pulumi:dev::proj::Group::z-live";
    let middle_urn = "urn:pulumi:dev::proj::Group::m-live";
    let replacement_urn = "urn:pulumi:dev::proj::Group::a-replaced";
    let valid = export_bytes(vec![
        resource_object(
            z_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "z-live"})),
            ],
        ),
        resource_object(
            middle_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "m-live"})),
            ],
        ),
        resource_object(
            replacement_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("delete", json!(true)),
                ("id", json!("old-1")),
                ("inputs", json!({"value": "deleted-1"})),
            ],
        ),
        resource_object(
            replacement_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("delete", json!(true)),
                ("id", json!("old-2")),
                ("inputs", json!({"value": "deleted-2"})),
            ],
        ),
        resource_object(
            replacement_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("id", json!("new")),
                ("inputs", json!({"value": "replacement"})),
            ],
        ),
    ]);
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid))
        .map_err(|error| error.to_string())?;
    check_equal(previews.len(), 3)?;
    check_equal(
        previews
            .iter()
            .map(|preview| preview.declaration_id())
            .collect::<Vec<_>>(),
        vec![z_urn, middle_urn, replacement_urn],
    )?;
    for (preview, expected) in previews.iter().zip(["z-live", "m-live", "replacement"]) {
        check_true(
            matches!(
                preview.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == expected
            ),
            "deleted or reordered row supplied the wrong preview properties",
        )?;
    }

    let duplicate_live = export_bytes(vec![
        resource_object(
            z_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "first"})),
            ],
        ),
        resource_object(
            z_urn,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "second"})),
            ],
        ),
    ]);
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&duplicate_live)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::DuplicateUrn,
        )),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid)),
        Ok(previews),
    )
}

#[test]
fn public_preview_accepts_colon_component_alias_grammar() -> Result<(), String> {
    let urn = "urn:pulumi:dev::proj::Group:Parent$Group:Child::example";
    check_equal(
        PulumiUrn::parse(urn).map(|parsed| parsed.key().to_owned()),
        Ok(urn.to_owned()),
    )?;
    let bytes = export_bytes(vec![resource_object(
        urn,
        "Group:Child",
        vec![
            ("custom", json!(false)),
            ("inputs", json!({"value": "component"})),
        ],
    )]);
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&bytes))
        .map_err(|error| error.to_string())?;
    check_equal(previews.len(), 1)?;
    let preview = previews
        .first()
        .ok_or("missing aliased component preview")?;
    check_equal(preview.declaration_id(), urn)?;
    check_equal(preview.configuration().resource_type(), "Group:Child")?;
    check_true(
        matches!(
            preview.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                if value == "component"
        ),
        "aliased component preview lost its own properties",
    )
}

#[test]
fn public_v4_replace_with_references_validate_and_recover() -> Result<(), String> {
    const FIRST: &str = "urn:pulumi:dev::proj::Group::replace-first";
    const SECOND: &str = "urn:pulumi:dev::proj::Group::replace-second";
    const MISSING: &str = "urn:pulumi:dev::proj::Group::replace-missing";

    let self_reference = v4_export_bytes(vec![resource_object(
        FIRST,
        "Group",
        vec![
            ("custom", json!(false)),
            ("replaceWith", json!([FIRST])),
            ("inputs", json!({"value": "self"})),
        ],
    )]);
    check_equal(
        parse_pulumi_export(&self_reference),
        Err(PulumiError::InvalidResource),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&self_reference)),
        Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::InvalidResource,
        )),
    )?;

    let cycle = [
        resource_object(
            FIRST,
            "Group",
            vec![
                ("custom", json!(false)),
                ("replaceWith", json!([SECOND])),
                ("inputs", json!({"value": "first-cycle"})),
            ],
        ),
        resource_object(
            SECOND,
            "Group",
            vec![
                ("custom", json!(false)),
                ("replaceWith", json!([FIRST])),
                ("inputs", json!({"value": "second-cycle"})),
            ],
        ),
    ];
    for rows in [
        vec![cycle[0].clone(), cycle[1].clone()],
        vec![cycle[1].clone(), cycle[0].clone()],
    ] {
        let bytes = v4_export_bytes(rows);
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

    let missing_reference = v4_export_bytes(vec![resource_object(
        SECOND,
        "Group",
        vec![
            ("custom", json!(false)),
            ("replaceWith", json!([MISSING])),
            ("inputs", json!({"value": "missing"})),
        ],
    )]);
    check_equal(
        parse_pulumi_export(&missing_reference),
        Err(PulumiError::InvalidUrn),
    )?;
    check_equal(
        preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&missing_reference)),
        Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidUrn)),
    )?;

    let valid = v4_export_bytes(vec![
        resource_object(
            SECOND,
            "Group",
            vec![
                ("custom", json!(false)),
                ("replaceWith", json!([FIRST])),
                ("inputs", json!({"value": "second"})),
            ],
        ),
        resource_object(
            FIRST,
            "Group",
            vec![
                ("custom", json!(false)),
                ("inputs", json!({"value": "first"})),
            ],
        ),
    ]);
    let parsed = parse_pulumi_export(&valid).map_err(|error| error.to_string())?;
    check_equal(
        parsed
            .declarations()
            .map(|resource| resource.urn().key())
            .collect::<Vec<_>>(),
        vec![SECOND, FIRST],
    )?;
    let previews = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(&valid))
        .map_err(|error| error.to_string())?;
    check_equal(
        previews
            .iter()
            .map(|preview| preview.declaration_id())
            .collect::<Vec<_>>(),
        vec![SECOND, FIRST],
    )?;
    for (preview, expected) in previews.iter().zip(["second", "first"]) {
        check_true(
            matches!(
                preview.configuration().property("value"),
                Ok(DeclaredPropertyValue::Known(DeclaredValue::String(value)))
                    if value == expected
            ),
            "replaceWith preview paired the wrong properties with its resource",
        )?;
    }
    Ok(())
}

#[test]
fn invalid_urn_duplicate_and_inconsistent_stack_reject() -> Result<(), String> {
    check_equal(
        parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:not:pulumi","type":"aws:s3/bucket:Bucket"}]}}"#,
        ),
        Err(PulumiError::InvalidUrn),
    )?;
    let duplicate = export_bytes(vec![
        resource_object(URN, RESOURCE_TYPE, vec![]),
        resource_object(
            "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::a",
            RESOURCE_TYPE,
            vec![],
        ),
        resource_object(URN, RESOURCE_TYPE, vec![]),
    ]);
    let malformed_delete = export_bytes(vec![resource_object(
        URN,
        RESOURCE_TYPE,
        vec![("delete", json!("true"))],
    )]);
    check_equal(
        parse_pulumi_export(&malformed_delete),
        Err(PulumiError::InvalidResource),
    )?;
    let replacing = export_bytes(vec![
        resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("delete", json!(true)), ("id", json!("old"))],
        ),
        resource_object(URN, RESOURCE_TYPE, vec![("id", json!("new"))]),
    ]);
    let replacing_with_multiple_deletes = export_bytes(vec![
        resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("delete", json!(true)), ("id", json!("old-1"))],
        ),
        resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("delete", json!(true)), ("id", json!("old-2"))],
        ),
        resource_object(URN, RESOURCE_TYPE, vec![("id", json!("live"))]),
    ]);
    let replacement_export =
        parse_pulumi_export(&replacing_with_multiple_deletes).map_err(|error| error.to_string())?;
    check_equal(replacement_export.resources().len(), 1)?;
    check_equal(
        replacement_export
            .resources()
            .first()
            .and_then(|resource| resource.id()),
        Some("live"),
    )?;
    let replaced = parse_pulumi_export(&replacing).map_err(|error| error.to_string())?;
    check_equal(replaced.resources().len(), 1)?;
    check_equal(
        replaced
            .resources()
            .first()
            .and_then(|resource| resource.id()),
        Some("new"),
    )?;
    check_equal(
        parse_pulumi_export(&export_bytes(vec![resource_object(
            URN,
            RESOURCE_TYPE,
            vec![("delete", json!(true))],
        )])),
        Err(PulumiError::IncompleteExport),
    )?;
    check_equal(
        parse_pulumi_export(&duplicate),
        Err(PulumiError::DuplicateUrn),
    )?;
    let other_stack = "urn:pulumi:prod::proj::aws:s3/bucket:Bucket::b";
    let inconsistent_stack = export_bytes(vec![
        resource_object(URN, RESOURCE_TYPE, vec![]),
        resource_object(other_stack, RESOURCE_TYPE, vec![]),
    ]);
    check_equal(
        parse_pulumi_export(&inconsistent_stack),
        Err(PulumiError::InconsistentStack),
    )?;
    let other_project = "urn:pulumi:dev::other::aws:s3/bucket:Bucket::b";
    let inconsistent_project = export_bytes(vec![
        resource_object(URN, RESOURCE_TYPE, vec![]),
        resource_object(other_project, RESOURCE_TYPE, vec![]),
    ]);
    check_equal(
        parse_pulumi_export(&inconsistent_project),
        Err(PulumiError::InconsistentStack),
    )?;
    Ok(())
}
