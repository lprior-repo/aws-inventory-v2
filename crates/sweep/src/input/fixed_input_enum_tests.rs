use super::{merge_input_value, root_bindings};
use catalog_tool::{
    classes::DenyList, endpoints, kind_map, names, overlay, runtime_catalog, smithy,
};
use inventory_core::{
    catalog::{
        Catalog, CatalogError, CatalogKey, kind_code,
        runtime::{RuntimeCatalog, RuntimeCatalogError},
    },
    record::{FieldId, Key, ListRef, Record, Value, ValueRef, encode_list},
};
use overlay::FixedValue;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

type Failure = Box<dyn std::error::Error>;
type TestResult = Result<(), Failure>;
type ValueResult<'a> = Result<&'a mut Value, Failure>;

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n.fixed#Service":{"type":"service","version":"1","operations":[{"target":"n.fixed#ListClusters"}],"traits":{"aws.api#service":{"sdkId":"Fixed","endpointPrefix":"fixed","arnNamespace":"fixed"},"aws.auth#sigv4":{"name":"fixed"},"PROTOCOL":{}}},
"n.fixed#ListClusters":{"type":"operation","input":{"target":"n.fixed#Input"},"output":{"target":"n.fixed#Output"},"traits":{"smithy.api#http":{"method":"POST","uri":"/clusters"}}},
"n.fixed#Input":{"type":"structure","members":{"Filters":{"target":"n.fixed#Filters"},"Attributes":{"target":"n.fixed#Attributes"}}},
"n.fixed#Filters":{"type":"list","member":{"target":"n.fixed#Filter","traits":{"smithy.api#xmlName":"Filter"}}},
"n.fixed#Filter":{"type":"structure","members":{"Name":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},"Values":{"target":"n.fixed#Values","traits":{"smithy.api#required":{}}},"Threshold":{"target":"n.fixed#SmallCount"},"Ratio":{"target":"n.fixed#Ratio"},"Payload":{"target":"n.fixed#ShortBlob"},"Unicode":{"target":"n.fixed#ShortText"},"Single":{"target":"n.fixed#Single"},"Wide":{"target":"smithy.api#Double"},"Mode":{"target":"n.fixed#Mode"},"Legacy":{"target":"n.fixed#Legacy"},"Label":{"target":"n.fixed#Label","traits":{"smithy.api#pattern":"-7$"}},"Unsupported":{"target":"n.fixed#Unsupported"},"Engine":{"target":"n.fixed#Engine"},"Items":{"target":"n.fixed#Modes"},"Attributes":{"target":"n.fixed#ModeMap"}}},
"n.fixed#Values":{"type":"list","member":{"target":"n.fixed#Engine","traits":{"smithy.api#xmlName":"Value"}}},
"n.fixed#Engine":{"type":"enum","members":{"Neptune":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":"neptune"}},"DocDB":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":"docdb"}},"Aurora":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":"aurora-mysql"}}}},
"n.fixed#SmallCount":{"type":"byte","traits":{"smithy.api#range":{"min":0,"max":7}}},
"n.fixed#Ratio":{"type":"double","traits":{"smithy.api#range":{"min":0,"max":1}}},
"n.fixed#ShortBlob":{"type":"blob","traits":{"smithy.api#length":{"max":2}}},
"n.fixed#ShortText":{"type":"string","traits":{"smithy.api#length":{"max":2}}},
"n.fixed#Single":{"type":"float"},
"n.fixed#Mode":{"type":"intEnum","members":{"One":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":1}},"Seven":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":7}}}},
"n.fixed#Legacy":{"type":"string","traits":{"smithy.api#enum":[{"value":"owned"},{"value":"shared"}]}},
"n.fixed#Label":{"type":"string","traits":{"smithy.api#pattern":"^ok-[0-9]+$"}},
"n.fixed#Unsupported":{"type":"string","traits":{"smithy.api#pattern":"(?=a)"}},
"n.fixed#Attributes":{"type":"map","key":{"target":"n.fixed#Owner"},"value":{"target":"smithy.api#String"}},
"n.fixed#Owner":{"type":"enum","members":{"Owner":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":"owner"}},"Secondary":{"target":"smithy.api#Unit","traits":{"smithy.api#enumValue":"secondary"}}}},
"n.fixed#Modes":{"type":"list","member":{"target":"n.fixed#Mode"}},
"n.fixed#ModeMap":{"type":"map","key":{"target":"n.fixed#Owner"},"value":{"target":"n.fixed#Mode"}},
"n.fixed#Output":{"type":"structure","members":{"Items":{"target":"n.fixed#Items"}}},
"n.fixed#Items":{"type":"list","member":{"target":"n.fixed#Cluster"}},
"n.fixed#Cluster":{"type":"structure","members":{"Id":{"target":"smithy.api#String"},"Engine":{"target":"smithy.api#String"}}}
}}"#;

const REGISTRY: &str = "Attributes\nEngine\nFilters\nId\nItems\nLabel\nLegacy\nMode\nName\nPayload\nRatio\nSingle\nThreshold\nUnicode\nUnsupported\nValues\nWide\n";

const KINDS: kind_map::MappingSource<'static> = kind_map::MappingSource {
    version: 1,
    reviewed: "2026-11-15",
    reviewer: "Structured input fixture",
    default_unmapped_reason: None,
    cfn: &[],
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    bootstraps: &[],
    api_only: &[kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::FixedCluster",
        reason: "Synthetic protocol fixture",
    }],
    operations: &[kind_map::OperationMapping {
        service: "fixed",
        operation: "ListClusters",
        kind: "AWS::ApiOnly::FixedCluster",
    }],
};

fn filters(engine: &str) -> Result<FixedValue, overlay::NameError> {
    Ok(FixedValue::list([FixedValue::structure([
        ("Name", FixedValue::String("engine".into())),
        ("Values", FixedValue::Strings(vec![engine.into()])),
    ])?]))
}

fn owner_inventory() -> Result<FixedValue, overlay::NameError> {
    FixedValue::map([("owner", FixedValue::String("inventory".into()))])
}

fn with_field(name: &str, value: FixedValue) -> Result<FixedValue, overlay::NameError> {
    Ok(FixedValue::list([FixedValue::structure([
        ("Name", FixedValue::String("engine".into())),
        ("Values", FixedValue::Strings(vec!["neptune".into()])),
        (name, value),
    ])?]))
}

fn write_model(directory: &Path) -> TestResult {
    let model = directory.join("models/fixed/service/2020-01-01");
    std::fs::create_dir_all(&model)?;
    std::fs::write(
        model.join("model.json"),
        MODEL.replace("PROTOCOL", "aws.protocols#awsJson1_0"),
    )?;
    Ok(())
}

fn enumerate_policy(
    filters: FixedValue,
    attributes: FixedValue,
) -> Result<overlay::OperationOverlay, Failure> {
    let mut policy = overlay::OperationOverlay::default();
    policy.class = Some(overlay::OverlayClass::Enumerate);
    policy.scope = Some(overlay::Scope::Region);
    policy.items = Some(overlay::ItemSelector::parse("Items")?);
    policy.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        "Id",
    )?]));
    policy.paginator = Some(overlay::Paginator::None);
    policy
        .fixed
        .insert(overlay::MemberPath::new("Filters")?, filters);
    policy
        .fixed
        .insert(overlay::MemberPath::new("Attributes")?, attributes);
    Ok(policy)
}

fn check_fixed(
    directory: &Path,
    filters: FixedValue,
    attributes: FixedValue,
) -> Result<overlay::CheckedOverlays, Failure> {
    write_model(directory)?;
    let policies = [overlay::ServiceOverlay::new(
        "fixed",
        vec![("ListClusters", enumerate_policy(filters, attributes)?)],
    )?];
    Ok(overlay::check_policies(
        directory,
        &policies,
        &DenyList::builtin(),
    )?)
}

fn fixed_endpoint() -> Result<endpoints::VerifiedEndpoint, Failure> {
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":"fixed","signingRegion":"us-east-1"}]});
    let endpoint = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://fixed.test","properties":properties}}]});
    let rules = endpoints::RuleSet::parse(Path::new("fixed-endpoint.json"), &endpoint)?;
    let cases: Vec<endpoints::Case> = serde_json::from_value(
        json!([{"params":{"Region":"us-east-1"},"expect":{"endpoint":{"url":"https://fixed.test","properties":properties}}}]),
    )?;
    let verified = rules
        .run_cases(&cases)?
        .verified_endpoint(Some("fixed"))
        .map_err(|error| format!("fixed-input fixture endpoint failed: {error:?}"))?;
    Ok(verified)
}

/// Compiles the fixture service with `filters` and the default owner attributes into
/// the signed runtime catalog bytes that the sweep loads.
fn compiled(filters: FixedValue) -> Result<Vec<u8>, Failure> {
    let directory = tempfile::tempdir()?;
    let checked = check_fixed(directory.path(), filters, owner_inventory()?)?;
    let registry = smithy::Registry::parse(REGISTRY)?;
    let base = smithy::build_catalog(directory.path(), &registry, "fixed-input-fixture")?;
    let kinds = KINDS.compile(&names::Exceptions::none())?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &BTreeMap::from([("fixed".to_owned(), fixed_endpoint()?)]),
    )?)
}

/// The input value that `invoke` receives for the fixture's `ListClusters` plan.
fn invoke_input(bytes: &[u8]) -> Result<Value, Failure> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let plan = catalog
        .lookup("fixed", "ListClusters")
        .ok_or("missing plan")?;
    let base = root_bindings(plan, None, None)?;
    Ok(merge_input_value(&base, &[])?)
}

fn fixture_field_id(name: &str) -> Result<u32, Failure> {
    smithy::Registry::parse(REGISTRY)?
        .id(name)
        .map(|id| id.value())
        .ok_or_else(|| -> Failure { format!("fixture field {name} absent").into() })
}

fn field_of<'a>(value: &'a Value, name: &str) -> Result<&'a Value, Failure> {
    match value {
        Value::Map(fields) => fields
            .get(&Key::Field(FieldId::new(fixture_field_id(name)?)?))
            .ok_or_else(|| "field absent".into()),
        _ => Err("map absent".into()),
    }
}

/// Field `field` of the first `Filters` entry in the invoke input.
fn filter_input<'a>(input: &'a Value, field: &str) -> Result<&'a Value, Failure> {
    let Value::List(filters) = field_of(input, "Filters")? else {
        return Err("Filters list absent".into());
    };
    field_of(filters.first().ok_or("first filter absent")?, field)
}

fn map_mut(value: &mut Value) -> Result<&mut BTreeMap<Key, Value>, Failure> {
    match value {
        Value::Map(values) => Ok(values),
        _ => Err("map absent".into()),
    }
}
fn field_mut(value: &mut Value, id: u32) -> Result<&mut Value, Failure> {
    map_mut(value)?
        .get_mut(&Key::Field(FieldId::new(id)?))
        .ok_or_else(|| "field absent".into())
}
fn first_mut(value: &mut Value) -> Result<&mut Value, Failure> {
    match value {
        Value::List(values) => values.first_mut().ok_or_else(|| "empty list".into()),
        _ => Err("list absent".into()),
    }
}

fn reseal(root: &mut Value) -> TestResult {
    let record = Record::encode(root)?;
    let extension = record
        .root()
        .get_field(FieldId::new(60_000)?)?
        .ok_or("extension absent")?;
    let ValueRef::Map(extension) = extension else {
        return Err("extension not a map".into());
    };
    let digest = inventory_core::catalog::runtime::compiled_inputs_sha256(extension)?;
    let provenance = field_mut(field_mut(root, 60_000)?, 7)?;
    *field_mut(provenance, 7)? = Value::Bytes(digest.to_vec());
    Ok(())
}

/// The fixture's `Filters` binding inside the catalog's extension tree.
fn literal_mut<'a>(root: &'a mut Value, input_name: &str) -> ValueResult<'a> {
    let plans = field_mut(field_mut(root, 60_000)?, 2)?;
    let bindings = field_mut(first_mut(plans)?, 7)?;
    let Value::List(bindings) = bindings else {
        return Err("bindings missing".into());
    };
    let path_key = Key::Field(FieldId::new(1)?);
    let input = fixture_field_id(input_name)?;
    let binding = bindings
        .iter_mut()
        .find(|binding| match binding {
            Value::Map(fields) => fields
                .get(&path_key)
                .is_some_and(|path| *path == Value::List(vec![Value::Int(i64::from(input))])),
            _ => false,
        })
        .ok_or("fixed binding absent")?;
    field_mut(binding, 3)
}

fn filter_field<'a>(root: &'a mut Value, field: &str) -> ValueResult<'a> {
    let Value::List(filters) = literal_mut(root, "Filters")? else {
        return Err("Filters list absent".into());
    };
    field_mut(
        filters.first_mut().ok_or("first filter absent")?,
        fixture_field_id(field)?,
    )
}

fn reject_resealed(bytes: &[u8], change: impl FnOnce(&mut Value) -> TestResult) -> TestResult {
    let record = Record::from_bytes(bytes.to_vec())?;
    let mut root = ValueRef::Map(record.root()).to_value()?;
    change(&mut root)?;
    reseal(&mut root)?;
    let forged = Record::encode(&root)?.into_bytes();
    assert!(matches!(
        RuntimeCatalog::from_bytes(&forged),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

fn change_shape_and_reseal_models(
    bytes: Vec<u8>,
    name: &str,
    change: impl FnOnce(&mut Value) -> TestResult,
) -> Result<Value, Failure> {
    let record = Record::from_bytes(bytes)?;
    let mut root = ValueRef::Map(record.root()).to_value()?;
    let encoded = first_mut(field_mut(&mut root, CatalogKey::Services.field()?.value())?)?;
    let Value::Bytes(bytes) = encoded else {
        return Err("service bytes missing".into());
    };
    let service_record = Record::from_bytes(bytes.clone())?;
    let mut service = ValueRef::Map(service_record.root()).to_value()?;
    let Value::List(shapes) = field_mut(&mut service, CatalogKey::Shapes.field()?.value())? else {
        return Err("shapes missing".into());
    };
    change(named_shape(shapes, name)?)?;
    let shapes_bytes = encode_list(shapes)?;
    let offsets = ListRef::from_bytes(&shapes_bytes)?
        .encoded_item_offsets()?
        .iter()
        .flat_map(|offset| offset.to_be_bytes())
        .collect();
    *field_mut(&mut service, CatalogKey::ShapeOffsets.field()?.value())? = Value::Bytes(offsets);
    *encoded = Value::Bytes(Record::encode(&service)?.into_bytes());
    reseal_models(&mut root)?;
    Ok(root)
}

fn named_shape<'a>(shapes: &'a mut [Value], name: &str) -> ValueResult<'a> {
    let name_key = Key::Field(CatalogKey::Name.field()?);
    shapes
        .iter_mut()
        .find(|shape| match shape {
            Value::Map(fields) => {
                matches!(fields.get(&name_key), Some(Value::Text(found)) if found == name)
            }
            _ => false,
        })
        .ok_or_else(|| "named shape missing".into())
}

fn reseal_models(root: &mut Value) -> TestResult {
    let mut base = root.clone();
    map_mut(&mut base)?
        .remove(&Key::Field(FieldId::new(60_000)?))
        .ok_or("extension missing")?;
    let digest = Sha256::digest(Record::encode(&base)?.into_bytes());
    let provenance = field_mut(field_mut(root, 60_000)?, 7)?;
    *field_mut(field_mut(provenance, 2)?, 2)? = Value::Bytes(digest.to_vec());
    reseal(root)
}

fn kind_value(kind: &str) -> Result<Value, Failure> {
    Ok(Value::Int(i64::try_from(
        kind_code(kind).ok_or("shape kind missing")?,
    )?))
}

fn remove_legacy_domain_and_reseal_models(bytes: Vec<u8>) -> Result<Value, Failure> {
    change_shape_and_reseal_models(bytes, "Legacy", |legacy| {
        let fields = map_mut(legacy)?;
        assert_eq!(
            fields.get(&Key::Field(CatalogKey::Kind.field()?)),
            Some(&kind_value("enum")?)
        );
        fields
            .remove(&Key::Field(CatalogKey::EnumValues.field()?))
            .ok_or("enum domain missing")?;
        Ok(())
    })
}

#[test]
fn given_valid_enums_when_scalar_and_aggregate_literals_are_resealed_then_forged_values_are_rejected()
-> TestResult {
    for (name, field, source, expected, forged) in [
        (
            "Engine",
            "Engine",
            FixedValue::String("neptune".into()),
            Value::Text("neptune".into()),
            Value::Text("unknown".into()),
        ),
        (
            "Mode",
            "Mode",
            FixedValue::Integer(1),
            Value::Int(1),
            Value::Int(6),
        ),
        (
            "Legacy",
            "Legacy",
            FixedValue::String("owned".into()),
            Value::Text("owned".into()),
            Value::Text("other".into()),
        ),
        (
            "Items",
            "Items",
            FixedValue::list([FixedValue::Integer(1), FixedValue::Integer(7)]),
            Value::List(vec![Value::Int(1), Value::Int(7)]),
            Value::List(vec![Value::Int(6)]),
        ),
        (
            "Attributes",
            "Attributes",
            FixedValue::map([("owner", FixedValue::Integer(1))])?,
            Value::Map(BTreeMap::from([(Key::Name("owner".into()), Value::Int(1))])),
            Value::Map(BTreeMap::from([(Key::Name("owner".into()), Value::Int(6))])),
        ),
    ] {
        let bytes = compiled(with_field(name, source)?)?;
        let input = invoke_input(&bytes)?;
        assert_eq!(filter_input(&input, field)?, &expected, "{name}");
        reject_resealed(&bytes, |root| {
            *filter_field(root, field)? = forged;
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn given_string_enum_list_when_valid_input_is_signed_then_resealed_unknown_element_is_rejected()
-> TestResult {
    let bytes = compiled(filters("neptune")?)?;
    let input = invoke_input(&bytes)?;
    assert_eq!(
        filter_input(&input, "Values")?,
        &Value::List(vec![Value::Text("neptune".into())])
    );
    reject_resealed(&bytes, |root| {
        *filter_field(root, "Values")? = Value::List(vec![Value::Text("not-a-wire-enum".into())]);
        Ok(())
    })
}

#[test]
fn given_enum_map_keys_when_valid_input_is_signed_then_resealed_unknown_keys_are_rejected()
-> TestResult {
    let bytes = compiled(filters("neptune")?)?;
    let input = invoke_input(&bytes)?;
    assert_eq!(
        field_of(&input, "Attributes")?,
        &Value::Map(BTreeMap::from([(
            Key::Name("owner".into()),
            Value::Text("inventory".into()),
        )]))
    );
    reject_resealed(&bytes, |root| {
        *literal_mut(root, "Attributes")? = Value::Map(BTreeMap::from([(
            Key::Name("not-an-owner".into()),
            Value::Text("inventory".into()),
        )]));
        Ok(())
    })?;
    let bytes = compiled(with_field(
        "Attributes",
        FixedValue::map([("owner", FixedValue::Integer(1))])?,
    )?)?;
    reject_resealed(&bytes, |root| {
        *filter_field(root, "Attributes")? = Value::Map(BTreeMap::from([(
            Key::Name("not-an-owner".into()),
            Value::Int(1),
        )]));
        Ok(())
    })
}

#[test]
fn given_legacy_enum_domain_deletion_when_both_receipts_are_resealed_then_only_unused_domains_are_accepted()
-> TestResult {
    let unused = remove_legacy_domain_and_reseal_models(compiled(filters("neptune")?)?)?;
    RuntimeCatalog::from_bytes(&Record::encode(&unused)?.into_bytes())?;

    let used = compiled(with_field("Legacy", FixedValue::String("owned".into()))?)?;
    let mut root = remove_legacy_domain_and_reseal_models(used)?;
    assert!(matches!(
        RuntimeCatalog::from_bytes(&Record::encode(&root)?.into_bytes()),
        Err(RuntimeCatalogError::Capability)
    ));
    *filter_field(&mut root, "Legacy")? = Value::Text("not-a-legacy-wire-enum".into());
    reseal(&mut root)?;
    assert!(matches!(
        RuntimeCatalog::from_bytes(&Record::encode(&root)?.into_bytes()),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

mod metadata {
    use super::*;

    type BytesResult = Result<Vec<u8>, Failure>;

    fn domain(bytes: Vec<u8>, name: &str, value: Value) -> BytesResult {
        let root = change_shape_and_reseal_models(bytes, name, |shape| {
            *field_mut(shape, CatalogKey::EnumValues.field()?.value())? = value;
            Ok(())
        })?;
        Ok(Record::encode(&root)?.into_bytes())
    }
    fn historical(bytes: Vec<u8>, name: &str) -> BytesResult {
        let root = change_shape_and_reseal_models(bytes, name, |shape| {
            *field_mut(shape, CatalogKey::Kind.field()?.value())? = kind_value("string")?;
            map_mut(shape)?
                .remove(&Key::Field(CatalogKey::EnumValues.field()?))
                .ok_or("domain missing")?;
            Ok(())
        })?;
        Ok(Record::encode(&root)?.into_bytes())
    }
    fn accepted(bytes: &[u8], name: &str, expected: ValueRef<'_>, member: bool) -> TestResult {
        RuntimeCatalog::from_bytes(bytes)?
            .lookup("fixed", "ListClusters")
            .ok_or("plan missing")?;
        let catalog = Catalog::borrow(bytes)?;
        let service = catalog.service("fixed")?.ok_or("service missing")?;
        let shapes = service.shapes()?.collect::<Result<Vec<_>, _>>()?;
        let shape = shapes
            .iter()
            .find(|shape| shape.name().is_ok_and(|found| found == name))
            .ok_or("shape missing")?;
        assert_eq!(shape.accepts_enum_value(expected)?, member);
        Ok(())
    }
    fn rejected(bytes: &[u8]) {
        assert!(matches!(
            RuntimeCatalog::from_bytes(bytes),
            Err(RuntimeCatalogError::Catalog(CatalogError::Field(
                CatalogKey::EnumValues
            )))
        ));
    }

    #[test]
    fn given_unused_enum_metadata_when_type_or_kind_is_invalid_then_public_loader_rejects_exact_field()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        for (name, value) in [
            ("Legacy", Value::Bool(true)),
            ("Legacy", Value::Null),
            ("Legacy", Value::List(vec![Value::Int(7)])),
            ("Mode", Value::Null),
            ("Mode", Value::List(vec![Value::Text("7".into())])),
            (
                "Mode",
                Value::List(vec![Value::Int(i64::from(i32::MAX) + 1)]),
            ),
            (
                "Mode",
                Value::List(vec![Value::Int(i64::from(i32::MIN) - 1)]),
            ),
        ] {
            rejected(&domain(base.clone(), name, value)?);
        }
        let root = change_shape_and_reseal_models(base, "Single", |shape| {
            map_mut(shape)?.insert(
                Key::Field(CatalogKey::EnumValues.field()?),
                Value::List(vec![Value::Text("wire".into())]),
            );
            Ok(())
        })?;
        rejected(&Record::encode(&root)?.into_bytes());
        Ok(())
    }

    #[test]
    fn given_unused_enum_count_when_below_at_or_above_limit_then_public_loader_enforces_exact_bound()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        for count in [65_535, 65_536] {
            let bytes = domain(
                base.clone(),
                "Legacy",
                Value::List(vec![Value::Text("wire".into()); count]),
            )?;
            accepted(&bytes, "Legacy", ValueRef::Text("wire"), true)?;
        }
        rejected(&domain(
            base,
            "Legacy",
            Value::List(vec![Value::Text("wire".into()); 65_537]),
        )?);
        Ok(())
    }

    #[test]
    fn given_unused_enum_text_when_utf8_bytes_cross_limit_then_public_loader_enforces_exact_bound()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        for value in [format!("{}a", "é".repeat(8_191)), "é".repeat(8_192)] {
            let bytes = domain(
                base.clone(),
                "Legacy",
                Value::List(vec![Value::Text(value.clone())]),
            )?;
            accepted(&bytes, "Legacy", ValueRef::Text(&value), true)?;
        }
        rejected(&domain(
            base,
            "Legacy",
            Value::List(vec![Value::Text(format!("{}a", "é".repeat(8_192)))]),
        )?);
        Ok(())
    }

    #[test]
    fn given_unused_enum_table_when_total_text_crosses_limit_then_public_loader_enforces_exact_bound()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        let value = "x".repeat(16_384);
        let mut below = vec![Value::Text(value.clone()); 63];
        below.push(Value::Text("x".repeat(16_383)));
        accepted(
            &domain(base.clone(), "Legacy", Value::List(below))?,
            "Legacy",
            ValueRef::Text(&value),
            true,
        )?;
        let mut at = vec![Value::Text(value.clone()); 64];
        accepted(
            &domain(base.clone(), "Legacy", Value::List(at.clone()))?,
            "Legacy",
            ValueRef::Text(&value),
            true,
        )?;
        at.push(Value::Text("x".into()));
        rejected(&domain(base, "Legacy", Value::List(at))?);
        Ok(())
    }

    #[test]
    fn given_unused_empty_duplicate_and_wildcard_domains_when_loaded_then_set_membership_is_literal()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        accepted(
            &domain(base.clone(), "Legacy", Value::List(vec![]))?,
            "Legacy",
            ValueRef::Text("anything"),
            false,
        )?;
        let bytes = domain(
            base,
            "Legacy",
            Value::List(vec![
                Value::Text("*".into()),
                Value::Text("*".into()),
                Value::Text("wire".into()),
            ]),
        )?;
        accepted(&bytes, "Legacy", ValueRef::Text("*"), true)?;
        accepted(&bytes, "Legacy", ValueRef::Text("wire"), true)?;
        accepted(&bytes, "Legacy", ValueRef::Text("anything"), false)
    }

    #[test]
    fn given_historical_unknown_string_domains_when_unused_then_readable_but_scalar_list_and_map_key_use_fail_closed()
    -> TestResult {
        let base = compiled(filters("neptune")?)?;
        let unused = historical(base.clone(), "Legacy")?;
        accepted(&unused, "Legacy", ValueRef::Text("owned"), false)?;
        let scalar = compiled(with_field("Legacy", FixedValue::String("owned".into()))?)?;
        for (bytes, name) in [
            (scalar, "Legacy"),
            (base.clone(), "Engine"),
            (base, "Owner"),
        ] {
            let bytes = historical(bytes, name)?;
            assert!(matches!(
                RuntimeCatalog::from_bytes(&bytes),
                Err(RuntimeCatalogError::Capability)
            ));
        }
        Ok(())
    }

    #[test]
    fn given_ordinary_named_string_when_explicit_unconstrained_marker_is_compiled_then_signing_succeeds_but_marker_deletion_rejects_use()
    -> TestResult {
        let bytes = compiled(with_field("Label", FixedValue::String("ok-7".into()))?)?;
        let input = invoke_input(&bytes)?;
        assert_eq!(filter_input(&input, "Label")?, &Value::Text("ok-7".into()));
        let root = change_shape_and_reseal_models(bytes, "Label", |shape| {
            assert_eq!(
                field_mut(shape, CatalogKey::EnumValues.field()?.value())?,
                &Value::Null
            );
            map_mut(shape)?
                .remove(&Key::Field(CatalogKey::EnumValues.field()?))
                .ok_or("marker absent")?;
            Ok(())
        })?;
        let bytes = Record::encode(&root)?.into_bytes();
        assert!(matches!(
            RuntimeCatalog::from_bytes(&bytes),
            Err(RuntimeCatalogError::Capability)
        ));
        Ok(())
    }
}

mod source_membership {
    use super::*;

    type CheckResult = Result<overlay::CheckedOverlays, Failure>;

    fn check(literal: FixedValue, attributes: FixedValue) -> CheckResult {
        let directory = tempfile::tempdir()?;
        check_fixed(directory.path(), literal, attributes)
    }
    fn accepted(result: CheckResult) -> TestResult {
        let checked = result?;
        assert_eq!(checked.services().len(), 1);
        let service = checked.services().first().ok_or("checked service absent")?;
        assert_eq!(service.service(), "fixed");
        assert_eq!(service.callable().len(), 1);
        let operation = service
            .callable()
            .first()
            .ok_or("checked operation absent")?;
        assert_eq!(operation.operation(), "ListClusters");
        assert_eq!(operation.plan().fixed.len(), 2);
        Ok(())
    }
    fn rejected(result: CheckResult) -> TestResult {
        let error = result.err().ok_or("invalid enum accepted before augment")?;
        let Some(overlay::CheckError::Violations(violations)) =
            error.downcast_ref::<overlay::CheckError>()
        else {
            return Err(format!("expected source InvalidValue, got {error}").into());
        };
        assert_eq!(
            violations
                .iter()
                .map(|violation| violation.rule())
                .collect::<Vec<_>>(),
            vec![overlay::ViolationRule::InvalidValue]
        );
        let violation = violations.first().ok_or("violation absent")?;
        assert_eq!(violation.service(), "fixed");
        assert_eq!(violation.operation(), "ListClusters");
        Ok(())
    }

    #[test]
    fn given_integer_enum_list_when_policy_checked_before_augment_then_unknown_element_is_invalid_value()
    -> TestResult {
        accepted(check(
            with_field(
                "Items",
                FixedValue::list([FixedValue::Integer(1), FixedValue::Integer(7)]),
            )?,
            owner_inventory()?,
        ))?;
        rejected(check(
            with_field("Items", FixedValue::list([FixedValue::Integer(6)]))?,
            owner_inventory()?,
        ))
    }

    #[test]
    fn given_integer_enum_map_value_when_policy_checked_before_augment_then_unknown_value_is_invalid_value()
    -> TestResult {
        accepted(check(
            with_field(
                "Attributes",
                FixedValue::map([("owner", FixedValue::Integer(7))])?,
            )?,
            owner_inventory()?,
        ))?;
        rejected(check(
            with_field(
                "Attributes",
                FixedValue::map([("owner", FixedValue::Integer(6))])?,
            )?,
            owner_inventory()?,
        ))
    }

    #[test]
    fn given_nested_enum_map_key_when_policy_checked_before_augment_then_unknown_key_is_invalid_value()
    -> TestResult {
        accepted(check(
            with_field(
                "Attributes",
                FixedValue::map([("owner", FixedValue::Integer(1))])?,
            )?,
            owner_inventory()?,
        ))?;
        rejected(check(
            with_field(
                "Attributes",
                FixedValue::map([("not-an-owner", FixedValue::Integer(1))])?,
            )?,
            owner_inventory()?,
        ))
    }

    #[test]
    fn given_top_level_enum_map_key_when_policy_checked_before_augment_then_unknown_key_is_invalid_value()
    -> TestResult {
        accepted(check(filters("neptune")?, owner_inventory()?))?;
        rejected(check(
            filters("neptune")?,
            FixedValue::map([("not-an-owner", FixedValue::String("inventory".into()))])?,
        ))
    }
}
