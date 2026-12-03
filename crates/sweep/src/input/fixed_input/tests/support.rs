use crate::{
    input::{merge_input_value, root_bindings},
    sdk_test_support::TestResult,
};
use catalog_tool::{
    classes::DenyList, endpoints, kind_map, names, overlay, runtime_catalog, smithy,
};
use inventory_core::{
    catalog::runtime::{RuntimeCatalog, RuntimeCatalogError},
    record::{FieldId, Key, Record, Value, ValueRef},
};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

pub(super) type Failure = Box<dyn std::error::Error>;
pub(super) type ValueResult<'a> = Result<&'a mut Value, Failure>;

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n.fixed#Service":{"type":"service","version":"1","operations":[{"target":"n.fixed#ListClusters"}],"traits":{"aws.api#service":{"sdkId":"Fixed","endpointPrefix":"fixed","arnNamespace":"fixed"},"aws.auth#sigv4":{"name":"fixed"},"PROTOCOL":{}}},
"n.fixed#ListClusters":{"type":"operation","input":{"target":"n.fixed#Input"},"output":{"target":"n.fixed#Output"},"traits":{"smithy.api#http":{"method":"POST","uri":"/clusters"}}},
"n.fixed#Input":{"type":"structure","members":{"Filters":{"target":"n.fixed#Filters"},"Attributes":{"target":"n.fixed#Attributes"}}},
"n.fixed#Filters":{"type":"list","member":{"target":"n.fixed#Filter","traits":{"smithy.api#xmlName":"Filter"}}},
"n.fixed#Filter":{"type":"structure","members":{"Name":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},"Values":{"target":"n.fixed#Values","traits":{"smithy.api#required":{}}},"Threshold":{"target":"n.fixed#SmallCount"},"Ratio":{"target":"n.fixed#Ratio"},"Payload":{"target":"n.fixed#ShortBlob"},"Unicode":{"target":"n.fixed#ShortText"},"Single":{"target":"n.fixed#Single"},"Wide":{"target":"smithy.api#Double"},"Mode":{"target":"n.fixed#Mode"},"Legacy":{"target":"n.fixed#Legacy"},"Label":{"target":"n.fixed#Label","traits":{"smithy.api#pattern":"-7$"}},"Unsupported":{"target":"n.fixed#Unsupported"},"Engine":{"target":"n.fixed#Engine"},"Items":{"target":"n.fixed#Modes"},"Attributes":{"target":"n.fixed#ModeMap"},"StringMap":{"target":"n.fixed#StringMap"}}},
    "n.fixed#StringMap":{"type":"map","key":{"target":"smithy.api#String"},"value":{"target":"smithy.api#String"}},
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

const REGISTRY: &str = "Attributes\nEngine\nFilters\nId\nItems\nLabel\nLegacy\nMode\nName\nPayload\nRatio\nSingle\nStringMap\nThreshold\nUnicode\nUnsupported\nValues\nWide\n";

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

/// `Filters` literal with one filter selecting `engine`.
pub(super) fn filters(engine: &str) -> Result<overlay::FixedValue, overlay::NameError> {
    Ok(overlay::FixedValue::list([overlay::FixedValue::structure(
        [
            ("Name", overlay::FixedValue::String("engine".into())),
            ("Values", overlay::FixedValue::Strings(vec![engine.into()])),
        ],
    )?]))
}

/// `Filters` literal with one filter that selects `neptune` and carries a named member.
pub(super) fn with_field(
    name: &str,
    value: overlay::FixedValue,
) -> Result<overlay::FixedValue, overlay::NameError> {
    let fixed_name = ("Name", overlay::FixedValue::String("engine".into()));
    if name == "Values" {
        return Ok(overlay::FixedValue::list([overlay::FixedValue::structure(
            [fixed_name, (name, value)],
        )?]));
    }
    Ok(overlay::FixedValue::list([overlay::FixedValue::structure(
        [
            fixed_name,
            (
                "Values",
                overlay::FixedValue::Strings(vec!["neptune".into()]),
            ),
            (name, value),
        ],
    )?]))
}

pub(super) fn field_id(name: &str) -> Result<FieldId, Failure> {
    smithy::Registry::parse(REGISTRY)?
        .id(name)
        .ok_or_else(|| -> Failure { format!("fixture field {name} absent").into() })
}

fn owner_inventory() -> Result<overlay::FixedValue, overlay::NameError> {
    overlay::FixedValue::map([("owner", overlay::FixedValue::String("inventory".into()))])
}

pub(super) fn fixed_endpoint() -> Result<endpoints::VerifiedEndpoint, Failure> {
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

/// Compiles the fixture service for `protocol` with `literal` as the `Filters` literal and
/// the default owner attributes, returning the signed runtime catalog bytes.
pub(super) fn compiled(protocol: &str, literal: overlay::FixedValue) -> Result<Vec<u8>, Failure> {
    compiled_inputs(protocol, literal, owner_inventory()?, fixed_endpoint()?)
}

/// Like [`compiled`], with explicit `Attributes` literal and verified endpoint.
pub(super) fn compiled_inputs(
    protocol: &str,
    literal: overlay::FixedValue,
    attributes: overlay::FixedValue,
    verified: endpoints::VerifiedEndpoint,
) -> Result<Vec<u8>, Failure> {
    let directory = tempfile::tempdir()?;
    let model = directory.path().join("models/fixed/service/2020-01-01");
    std::fs::create_dir_all(&model)?;
    std::fs::write(
        model.join("model.json"),
        MODEL.replace("PROTOCOL", protocol),
    )?;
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
        .insert(overlay::MemberPath::new("Filters")?, literal);
    policy
        .fixed
        .insert(overlay::MemberPath::new("Attributes")?, attributes);
    let policies = [overlay::ServiceOverlay::new(
        "fixed",
        vec![("ListClusters", policy)],
    )?];
    let checked = overlay::check_policies(directory.path(), &policies, &DenyList::builtin())?;
    let registry = smithy::Registry::parse(REGISTRY)?;
    let base = smithy::build_catalog(directory.path(), &registry, "fixed-input-fixture")?;
    let kinds = KINDS.compile(&names::Exceptions::none())?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &BTreeMap::from([("fixed".to_owned(), verified)]),
    )?)
}

/// The input value that `invoke` receives for the fixture's `ListClusters` plan.
pub(super) fn invoke_input(bytes: &[u8]) -> Result<Value, Failure> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let plan = catalog
        .lookup("fixed", "ListClusters")
        .ok_or("missing plan")?;
    let base = root_bindings(plan, None, None)?;
    Ok(merge_input_value(&base, &[])?)
}

/// Field `field` of the first `Filters` entry in the invoke input.
pub(super) fn filter_input<'a>(input: &'a Value, field: &str) -> Result<&'a Value, Failure> {
    let Value::Map(root) = input else {
        return Err("map absent".into());
    };
    let Some(Value::List(filters)) = root.get(&Key::Field(field_id("Filters")?)) else {
        return Err("Filters list absent".into());
    };
    let Value::Map(filter) = filters.first().ok_or("first filter absent")? else {
        return Err("filter structure absent".into());
    };
    filter
        .get(&Key::Field(field_id(field)?))
        .ok_or_else(|| "filter field absent".into())
}

/// Asserts `error` is the `InvalidValue` violation from the overlay checker.
pub(super) fn assert_invalid_value(error: &(dyn std::error::Error + 'static)) -> TestResult {
    let Some(overlay::CheckError::Violations(violations)) =
        error.downcast_ref::<overlay::CheckError>()
    else {
        return Err(format!("expected InvalidValue, got {error}").into());
    };
    assert!(
        violations
            .iter()
            .any(|violation| violation.rule() == overlay::ViolationRule::InvalidValue)
    );
    Ok(())
}

pub(super) fn map_mut(value: &mut Value) -> Result<&mut BTreeMap<Key, Value>, Failure> {
    match value {
        Value::Map(values) => Ok(values),
        _ => Err("map absent".into()),
    }
}

pub(super) fn field_mut(value: &mut Value, id: u32) -> ValueResult<'_> {
    map_mut(value)?
        .get_mut(&Key::Field(FieldId::new(id)?))
        .ok_or_else(|| "field absent".into())
}

pub(super) fn first_mut(value: &mut Value) -> ValueResult<'_> {
    match value {
        Value::List(values) => values.first_mut().ok_or_else(|| "empty list".into()),
        _ => Err("list absent".into()),
    }
}

/// Recomputes the compiled-inputs digest so a forged tree passes the digest check and
/// only the structural checks can reject it.
pub(super) fn reseal(root: &mut Value) -> TestResult {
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

/// The fixture's `input` literal inside the catalog's extension tree (the `Filters` binding
/// is input field 3; `Attributes` is input field 1).
pub(super) fn literal_mut<'a>(root: &'a mut Value, input_name: &str) -> ValueResult<'a> {
    let plans = field_mut(field_mut(root, 60_000)?, 2)?;
    let bindings = field_mut(first_mut(plans)?, 7)?;
    let Value::List(bindings) = bindings else {
        return Err("bindings missing".into());
    };
    let path_key = Key::Field(FieldId::new(1)?);
    let input = field_id(input_name)?;
    let binding = bindings
        .iter_mut()
        .find(|binding| match binding {
            Value::Map(fields) => fields.get(&path_key).is_some_and(|path| {
                *path == Value::List(vec![Value::Int(i64::from(input.value()))])
            }),
            _ => false,
        })
        .ok_or("fixed binding absent")?;
    field_mut(binding, 3)
}

/// Applies `change` to the decoded catalog, reseals it, and asserts the loader rejects it
/// with `Capability`.
pub(super) fn reject_resealed(
    bytes: &[u8],
    change: impl FnOnce(&mut Value) -> TestResult,
) -> TestResult {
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
