use super::*;
use crate::record::{FieldId, Key, MapRef, Record, Value};
use std::collections::BTreeMap;

fn map_bytes(
    entries: impl IntoIterator<Item = (u32, Value)>,
) -> Result<Vec<u8>, crate::record::RecordError> {
    let fields = entries
        .into_iter()
        .map(|(field, value)| Ok((Key::Field(FieldId::new(field)?), value)))
        .collect::<Result<BTreeMap<_, _>, crate::record::RecordError>>()?;
    Ok(Record::encode(&Value::Map(fields))?.into_bytes())
}

#[test]
fn emit_aware_reader_rejects_skip_extension_field_26() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([(25, Value::Int(1)), (26, Value::List(Vec::new()))])?;
    let fields = MapRef::from_bytes_bounded(&bytes)?;
    assert!(matches!(
        metadata::only_fields(fields, &(1..=25).collect::<Vec<_>>()),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn item_root_rejects_extra_fields() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([(1, Value::Int(0)), (9, Value::Int(2))])?;
    assert!(matches!(
        item_plan(5, MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn nested_item_requires_v6_while_legacy_paths_still_decode()
-> Result<(), Box<dyn std::error::Error>> {
    let path = Value::List(vec![Value::Int(11)]);
    let old = map_bytes([(1, Value::Int(1)), (2, path.clone())])?;
    let nested = map_bytes([
        (1, Value::Int(8)),
        (2, path),
        (3, Value::Int(12)),
        (4, Value::Int(13)),
    ])?;
    for version in [4, 5, 6, 7] {
        assert!(
            matches!(selection::item(version, MapRef::from_bytes_bounded(&old)?)?,
            ItemPlan::Path(path_path) if path_path.as_ref() == [FieldId::new(11)?])
        );
        let result = selection::item(version, MapRef::from_bytes_bounded(&nested)?);
        if version < 6 {
            assert!(matches!(result, Err(RuntimeCatalogError::Capability)));
        } else {
            assert!(matches!(result?, ItemPlan::Nested { parents, items, owner }
                if parents.as_ref() == [FieldId::new(11)?] && items == FieldId::new(12)? && owner == FieldId::new(13)?));
        }
    }
    Ok(())
}

#[test]
fn identity_rejects_extra_fields() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([
        (1, Value::Int(0)),
        (2, Value::List(vec![Value::Int(1)])),
        (9, Value::Int(2)),
    ])?;
    assert!(matches!(
        identity(MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn enumeration_purpose_rejects_region_fields() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([(1, Value::Int(0)), (2, Value::List(vec![Value::Int(1)]))])?;
    assert!(matches!(
        purpose(MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn account_binding_rejects_value_fields() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([
        (1, Value::List(vec![Value::Int(1)])),
        (2, Value::Int(0)),
        (3, Value::Text("extra".to_owned())),
    ])?;
    assert!(matches!(
        binding(ValueRef::Map(MapRef::from_bytes_bounded(&bytes)?)),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn null_region_status_is_absent() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([
        (1, Value::Int(2)),
        (2, Value::List(vec![Value::Int(1)])),
        (3, Value::List(vec![Value::Int(2)])),
        (4, Value::Null),
    ])?;
    assert!(matches!(
        purpose(MapRef::from_bytes_bounded(&bytes)?),
        Ok(PlanPurpose::RegionDiscovery {
            opt_in_status_path: None,
            ..
        })
    ));
    Ok(())
}

fn field_map(entries: &[(u32, Value)]) -> Result<Value, crate::record::RecordError> {
    let fields = entries
        .iter()
        .map(|(field, value)| Ok((Key::Field(FieldId::new(*field)?), value.clone())))
        .collect::<Result<BTreeMap<_, _>, crate::record::RecordError>>()?;
    Ok(Value::Map(fields))
}

fn exception(
    region: &str,
    url: &str,
    signing_name: &str,
    signing_region: &str,
) -> Result<Value, crate::record::RecordError> {
    field_map(&[
        (1, Value::Text(region.to_owned())),
        (2, Value::Text(url.to_owned())),
        (3, Value::Text(signing_name.to_owned())),
        (4, Value::Text(signing_region.to_owned())),
    ])
}

fn regional_endpoint(exceptions: Vec<Value>) -> Result<Vec<u8>, crate::record::RecordError> {
    map_bytes([
        (
            1,
            Value::Text("https://svc.{region}.example.com".to_owned()),
        ),
        (2, Value::Text("{region}".to_owned())),
        (3, Value::Text("svc".to_owned())),
        (4, Value::Int(1)),
        (5, Value::Int(0)),
        (6, Value::List(exceptions)),
    ])
}

#[test]
fn endpoint_exception_overrides_only_its_region() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = regional_endpoint(vec![exception(
        "eu-west-1",
        "https://svc-fips.eu-west-1.example.com",
        "svc-eu",
        "eu-west-1",
    )?])?;
    let template = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?;
    let eu_region = crate::inventory::RegionId::parse("eu-west-1")?;
    let eu = template.resolve(
        &eu_region,
        &crate::inventory::Region::Regional(eu_region.clone()),
    )?;
    assert_eq!(eu.url, "https://svc-fips.eu-west-1.example.com");
    assert_eq!(eu.signing_name, "svc-eu");
    assert_eq!(eu.signing_region, "eu-west-1");
    let us_region = crate::inventory::RegionId::parse("us-east-1")?;
    let us = template.resolve(
        &us_region,
        &crate::inventory::Region::Regional(us_region.clone()),
    )?;
    assert_eq!(us.url, "https://svc.us-east-1.example.com");
    assert_eq!(us.signing_name, "svc");
    assert_eq!(us.signing_region, "us-east-1");
    Ok(())
}

fn global_endpoint(exceptions: Vec<Value>) -> Result<Vec<u8>, crate::record::RecordError> {
    map_bytes([
        (1, Value::Text("https://svc.example.com".to_owned())),
        (2, Value::Text("us-east-1".to_owned())),
        (3, Value::Text("svc".to_owned())),
        (4, Value::Int(0)),
        (5, Value::Int(0)),
        (6, Value::List(exceptions)),
    ])
}

fn global_pseudo_region_exception(label: &str) -> Result<Value, crate::record::RecordError> {
    exception(
        label,
        "https://global-override.example.com",
        "svc-global",
        "us-east-1",
    )
}

#[test]
fn endpoint_exception_for_global_pseudo_region_applies_at_global_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = global_endpoint(vec![global_pseudo_region_exception("-")?])?;
    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.url, "https://global-override.example.com");
    assert_eq!(resolved.signing_name, "svc-global");
    Ok(())
}

#[test]
fn endpoint_exception_named_aws_global_applies_at_global_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = global_endpoint(vec![global_pseudo_region_exception("aws-global")?])?;
    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.url, "https://global-override.example.com");
    assert_eq!(resolved.signing_name, "svc-global");
    Ok(())
}

#[test]
fn global_pseudo_region_exception_ignored_under_regional_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = global_endpoint(vec![global_pseudo_region_exception("-")?])?;
    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Regional(home.clone()))?;
    assert_eq!(resolved.url, "https://svc.example.com");
    assert_eq!(resolved.signing_name, "svc");
    Ok(())
}

#[test]
fn regional_endpoint_ignores_global_pseudo_region_exception()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = regional_endpoint(vec![global_pseudo_region_exception("-")?])?;
    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.url, "https://svc.us-east-1.example.com");
    assert_eq!(resolved.signing_name, "svc");
    Ok(())
}

#[test]
fn home_region_exception_beats_global_pseudo_region_exception()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = global_endpoint(vec![
        global_pseudo_region_exception("-")?,
        exception(
            "us-east-1",
            "https://home-override.example.com",
            "svc-home",
            "us-east-1",
        )?,
    ])?;
    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.url, "https://home-override.example.com");
    assert_eq!(resolved.signing_name, "svc-home");
    Ok(())
}

#[test]
fn endpoint_policy_is_mandatory_and_versioned() -> Result<(), Box<dyn std::error::Error>> {
    use crate::catalog::runtime::PayloadHeaderPolicy;

    let legacy = regional_endpoint(Vec::new())?;
    assert!(matches!(
        endpoint(9, MapRef::from_bytes_bounded(&legacy)?),
        Err(RuntimeCatalogError::Capability)
    ));
    for (scheme, hash, expected) in [
        (0, 0, Some(PayloadHeaderPolicy::Omit)),
        (0, 1, Some(PayloadHeaderPolicy::Sha256)),
        (1, 0, None),
        (0, 2, None),
    ] {
        let bytes = map_bytes([
            (1, Value::Text("https://svc.example.com".to_owned())),
            (2, Value::Text("us-east-1".to_owned())),
            (3, Value::Text("svc".to_owned())),
            (4, Value::Int(0)),
            (5, Value::Int(0)),
            (7, Value::Int(scheme)),
            (8, Value::Int(hash)),
        ])?;
        let decoded = endpoint(9, MapRef::from_bytes_bounded(&bytes)?);
        match expected {
            Some(policy) => assert_eq!(decoded?.payload_header_policy, policy),
            None => assert!(matches!(decoded, Err(RuntimeCatalogError::Capability))),
        }
        assert!(matches!(
            endpoint(8, MapRef::from_bytes_bounded(&bytes)?),
            Err(RuntimeCatalogError::Capability)
        ));
    }
    Ok(())
}

#[test]
fn endpoint_rejects_unknown_field_seven() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = map_bytes([
        (1, Value::Text("https://svc.example.com".to_owned())),
        (2, Value::Text("us-east-1".to_owned())),
        (3, Value::Text("svc".to_owned())),
        (4, Value::Int(0)),
        (5, Value::Int(0)),
        (7, Value::Int(0)),
    ])?;
    assert!(matches!(
        endpoint(8, MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn endpoint_rejects_duplicate_exception_regions() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = regional_endpoint(vec![
        exception("eu-west-1", "https://a.example.com", "svc", "eu-west-1")?,
        exception("eu-west-1", "https://b.example.com", "svc", "eu-west-1")?,
    ])?;
    assert!(matches!(
        endpoint(8, MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

fn global_endpoint_with(
    path_mode: i64,
    extra: Vec<(u32, Value)>,
) -> Result<Vec<u8>, crate::record::RecordError> {
    let mut entries = vec![
        (1, Value::Text("https://svc.example.com".to_owned())),
        (2, Value::Text("us-east-1".to_owned())),
        (3, Value::Text("svc".to_owned())),
        (4, Value::Int(0)),
        (5, Value::Int(path_mode)),
    ];
    entries.extend(extra);
    map_bytes(entries)
}

#[test]
fn endpoint_path_modes_resolve_to_their_pinned_variants() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::catalog::runtime::EndpointPathMode;

    let home = crate::inventory::RegionId::parse("us-east-1")?;
    for (mode, expected) in [
        (0, EndpointPathMode::Standard),
        (1, EndpointPathMode::S3),
        (2, EndpointPathMode::S3Control),
        (3, EndpointPathMode::NoNormalization),
    ] {
        let bytes = global_endpoint_with(mode, Vec::new())?;
        let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
            .resolve(&home, &crate::inventory::Region::Global)?;
        assert_eq!(resolved.path_mode, expected, "mode {mode}");
    }
    let bytes = global_endpoint_with(4, Vec::new())?;
    assert!(matches!(
        endpoint(8, MapRef::from_bytes_bounded(&bytes)?),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn legacy_endpoint_without_payload_fields_resolves_to_omit()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::catalog::runtime::PayloadHeaderPolicy;

    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let bytes = global_endpoint_with(0, Vec::new())?;
    let resolved = endpoint(8, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.payload_header_policy, PayloadHeaderPolicy::Omit);
    Ok(())
}

#[test]
fn v9_endpoint_resolves_payload_policy_and_path_mode_together()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::catalog::runtime::{EndpointPathMode, PayloadHeaderPolicy};

    let home = crate::inventory::RegionId::parse("us-east-1")?;
    let bytes = global_endpoint_with(2, vec![(7, Value::Int(0)), (8, Value::Int(1))])?;
    let resolved = endpoint(9, MapRef::from_bytes_bounded(&bytes)?)?
        .resolve(&home, &crate::inventory::Region::Global)?;
    assert_eq!(resolved.payload_header_policy, PayloadHeaderPolicy::Sha256);
    assert_eq!(resolved.path_mode, EndpointPathMode::S3Control);
    Ok(())
}

#[test]
fn v9_payload_fields_must_be_exactly_the_integer_pair() -> Result<(), Box<dyn std::error::Error>> {
    let shapes = [
        vec![(7, Value::Int(0))],
        vec![(8, Value::Int(0))],
        vec![(7, Value::Text("0".to_owned())), (8, Value::Int(0))],
        vec![(7, Value::Int(0)), (8, Value::Text("0".to_owned()))],
        vec![(7, Value::Int(0)), (8, Value::Int(0)), (9, Value::Int(0))],
    ];
    for extra in shapes {
        let bytes = global_endpoint_with(0, extra)?;
        assert!(matches!(
            endpoint(9, MapRef::from_bytes_bounded(&bytes)?),
            Err(RuntimeCatalogError::Capability)
        ));
    }
    Ok(())
}

#[test]
fn review_evidence_preserves_independent_flags_and_rejects_unknown_values()
-> Result<(), Box<dyn std::error::Error>> {
    let fields = |[machine, manual, fixture, emulator]: [i64; 4]| {
        map_bytes([
            (1, Value::Text("source".into())),
            (2, Value::Text("reviewer".into())),
            (3, Value::Text("date".into())),
            (4, Value::Text("version".into())),
            (5, Value::Int(machine)),
            (6, Value::Int(manual)),
            (7, Value::Int(fixture)),
            (8, Value::Int(emulator)),
        ])
    };
    for flags in [
        [1, 0, 0, 0],
        [0, 1, 0, 0],
        [0, 0, 1, 0],
        [0, 0, 0, 1],
        [1; 4],
        [0; 4],
    ] {
        let bytes = fields(flags)?;
        let evidence = review(MapRef::from_bytes_bounded(&bytes)?)?.evidence;
        assert_eq!(
            [
                evidence.machine_reviewed,
                evidence.manually_reviewed,
                evidence.fixture_tested,
                evidence.emulator_tested
            ]
            .map(i64::from),
            flags
        );
    }
    for invalid in [[2, 0, 0, 0], [0, -1, 0, 0], [0, 0, 2, 0], [0, 0, 0, -1]] {
        let bytes = fields(invalid)?;
        assert!(matches!(
            review(MapRef::from_bytes_bounded(&bytes)?),
            Err(RuntimeCatalogError::Capability)
        ));
    }
    Ok(())
}
