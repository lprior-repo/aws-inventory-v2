use crate::consumer_fixture as native;
use crate::test_bindings as synthetic;
mod native_pages;
mod persistence;

use super::*;
use crate::{execution::routing, input::empty_record};
use inventory_core::{catalog::runtime::RuntimeCatalog, record::Key};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

use synthetic::TestResult;

#[test]
fn given_region_list_when_roots_are_routed_then_request_record_uses_actual_request_region()
-> TestResult {
    let bytes = synthetic::compiled(1, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("bindings", "ListParents0")
        .ok_or("root missing")?;
    assert!(!input::requires_parent(plan));
    let home = RegionId::parse("us-east-1")?;
    for region in [
        Region::Global,
        Region::Regional(RegionId::parse("us-west-2")?),
    ] {
        let routed = routing::request_region(plan, &region, &home, None)?;
        let base = input::root_bindings(plan, None, Some(&Region::Regional(routed.clone())))?;
        let request = input::merge_input(&base, &[])?;
        let binding = plan
            .bindings()
            .iter()
            .find(|binding| {
                matches!(
                    &binding.source,
                    inventory_core::catalog::runtime::BindingSource::RegionList
                )
            })
            .ok_or("region list binding missing")?;
        let field = binding.path.first().ok_or("region list path missing")?;
        let Some(ValueRef::List(actual)) = request.root().get_field(*field)? else {
            return Err("region list missing from request".into());
        };
        assert_eq!(actual.count()?, 1);
        let Some(ValueRef::Text(region_value)) = actual.get(0)? else {
            return Err("routed region missing from request".into());
        };
        assert_eq!(region_value, routed.as_str());
        assert_eq!(request.root().count()?, 2);
    }
    assert!(matches!(
        input::root_bindings(plan, None, None),
        Err(SweepError::Operation(
            "region list binding requires the routed request region"
        ))
    ));
    assert!(matches!(
        input::root_bindings(plan, None, Some(&Region::Global)),
        Err(SweepError::Operation(
            "region list binding requires the routed request region"
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn given_eight_alternative_producers_when_current_rows_are_projected_then_each_uses_its_same_actual_request()
-> TestResult {
    persistence::synthetic(8).await
}

#[tokio::test]
async fn given_lattice_service_or_network_when_projected_then_both_exact_arns_reach_the_native_resource_identifier()
-> TestResult {
    let compiled = native::compile(
        "vpc-lattice",
        "2022-11-30",
        &[
            "ListServices",
            "ListServiceNetworks",
            "ListAccessLogSubscriptions",
        ],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    assert!(compiled.fields.id("resourceIdentifier").is_some());
    native_pages::run(&catalog).await
}

#[tokio::test]
async fn given_workmail_users_groups_and_resources_when_projected_then_alias_group_and_mailbox_bindings_do_not_cross_parents()
-> TestResult {
    let compiled = native::compile(
        "workmail",
        "2017-10-01",
        &[
            "ListOrganizations",
            "ListUsers",
            "ListGroups",
            "ListResources",
            "ListAliases",
            "ListGroupsForEntity",
            "ListMailboxPermissions",
        ],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    native_pages::run(&catalog).await
}

#[tokio::test]
async fn given_branched_producer_when_unbranched_child_runs_then_only_ancestry_retains_the_source_stage()
-> TestResult {
    use catalog_tool::overlay;
    let source_stage = overlay::ExecutionBranch {
        discriminator: "producer-stage".into(),
        fixed: Default::default(),
        bind: Default::default(),
        emission: None,
        row_policy: None,
        scope: overlay::Scope::Region,
        request_region: None,
    };
    let bytes = synthetic::compiled_with_parents(
        1,
        |parent| parent.branches = vec![source_stage.clone()],
        |_| {},
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    persistence::unbranched_source(&catalog).await
}

#[test]
fn given_a_kinesis_stream_when_building_mapped_config_input_then_only_its_arn_identifies_it()
-> TestResult {
    let compiled = native::compile(
        "kinesis-video",
        "2017-09-30",
        &["ListStreams", "DescribeMappedResourceConfiguration"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let parent = catalog
        .lookup("kinesis-video", "ListStreams")
        .ok_or("parent")?;
    let child = catalog
        .lookup("kinesis-video", "DescribeMappedResourceConfiguration")
        .ok_or("child")?;
    let arn = "arn:aws:kinesisvideo:us-east-1:123456789012:stream/inventory/1";
    let field_registry = compiled.fields;
    let stream = Value::Map(BTreeMap::from([
        (
            production_key(&field_registry, "StreamARN")?,
            Value::Text(arn.to_owned()),
        ),
        (
            production_key(&field_registry, "StreamName")?,
            Value::Text("inventory".to_owned()),
        ),
    ]));
    let response = Record::encode(&Value::Map(BTreeMap::from([(
        production_key(&field_registry, "StreamInfoList")?,
        Value::List(vec![stream]),
    )])))?;
    let rows = record::item_records(&response, parent.items())?;
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let scope = ScopeKey::new(
        account.clone(),
        Region::Regional(region.clone()),
        ServiceId::parse(parent.service_name())?,
        OperationId::parse(parent.operation_name())?,
        None,
    )?;
    let sweep = SweepId::new("mapped-resources".into())?;
    let consumers = ConsumerIndex::build(&catalog)?;
    let context = Context::new(parent, &sweep, &account, &region, &consumers);
    let source = RowContext {
        row: rows.first().ok_or("stream row missing")?,
        parent: None,
        scope: &scope,
        ancestry: &DiscoveryContext::empty(),
    };
    assert!(input::requires_parent(child));
    let bindings = child.bindings();
    assert_eq!(bindings.len(), 1);
    let binding = bindings.first().ok_or("stream binding missing")?;
    let (dependent, value) = resolve_binding(&context, &region, &source, &binding.source)?;
    assert!(dependent);
    let request = input::merge_input(
        &empty_record()?,
        &[input::InputField {
            path: binding.path.clone(),
            value: value.ok_or("parent ARN missing")?,
        }],
    )?;
    let id = field_registry
        .id("StreamARN")
        .ok_or("StreamARN catalog field missing")?;
    assert!(matches!(
        request.root().get_field(id)?,
        Some(inventory_core::record::ValueRef::Text(text_value)) if text_value == arn
    ));
    Ok(())
}

fn production_key(fields: &catalog_tool::smithy::Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("catalog field {name} absent").into())
}
