use super::*;
use crate::execution::page::cursor;
use inventory_core::{
    catalog::runtime::{IdentityChoicePlan, IdentityLeafPlan, RuntimeCatalog, SelectionKind},
    record::{Float, Key, Value},
};
use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseError};
use std::collections::BTreeMap;
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn nested_map_extraction_matches_owned_encoding() -> TestResult {
    let nested = Value::Map(BTreeMap::from([
        (
            Key::Name("list".to_owned()),
            Value::List(vec![Value::Int(7)]),
        ),
        (
            Key::Name("text".to_owned()),
            Value::Text("value".to_owned()),
        ),
    ]));
    let parent = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("child".to_owned()),
        nested.clone(),
    )])))?;
    let reference = parent.root().get_name("child")?.ok_or("missing child")?;
    let actual = item_record(reference)?;
    assert_eq!(actual, Record::encode(&nested)?);
    Ok(())
}

fn nested_values() -> impl Strategy<Value = Value> {
    let scalar = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        proptest::num::f64::ANY.prop_map(|value| Value::Float(Float::new(value))),
        "[a-zA-Z0-9 ]{0,24}".prop_map(Value::Text),
        prop::collection::vec(any::<u8>(), 0..24).prop_map(Value::Bytes),
    ];
    scalar.prop_recursive(4, 64, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::List),
            prop::collection::btree_map("[a-zA-Z0-9_]{1,12}", inner, 0..5).prop_map(|entries| {
                Value::Map(
                    entries
                        .into_iter()
                        .map(|(name, value)| (Key::Name(name), value))
                        .collect(),
                )
            }),
        ]
    })
}

fn nested_maps() -> impl Strategy<Value = Value> {
    prop::collection::btree_map("[a-zA-Z0-9_]{1,12}", nested_values(), 0..6).prop_map(|entries| {
        Value::Map(
            entries
                .into_iter()
                .map(|(name, value)| (Key::Name(name), value))
                .collect(),
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1024,
        rng_seed: RngSeed::Fixed(0x10_9A_20),
        ..ProptestConfig::default()
    })]

    #[test]
    fn nested_map_fast_path_matches_encoder_for_generated_values(nested in nested_maps()) {
        let parent_value = Value::Map(BTreeMap::from([(Key::Name("item".to_owned()), nested.clone())]));
        let parent = Record::encode(&parent_value)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let child = parent.root().get_name("item")
            .map_err(|error| TestCaseError::fail(error.to_string()))?
            .ok_or_else(|| TestCaseError::fail("generated child map missing"))?;
        let actual = item_record(child)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected = Record::encode(&nested)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(actual.as_bytes(), expected.as_bytes());
        prop_assert_eq!(actual.content_hash(&Default::default()), expected.content_hash(&Default::default()));
    }
}

#[tokio::test]
async fn compiled_ec2_query_xml_projects_instance_ids_and_reservation_owners() -> TestResult {
    use inventory_core::catalog::runtime::{RuntimeCatalog, RuntimeProtocol};
    let catalog = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let resolved_catalog = RuntimeCatalog::from_bytes(&catalog)?;
    let plan = resolved_catalog
        .lookup("ec2", "DescribeInstances")
        .ok_or("DescribeInstances absent")?;
    assert_eq!(plan.kind().as_str(), "AWS::EC2::Instance");
    assert_eq!(plan.protocol(), RuntimeProtocol::Ec2Query);
    let xml = br#"<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/"><reservationSet>
      <item><ownerId>123456789012</ownerId><instancesSet><item><instanceId>i-one</instanceId></item><item><instanceId>i-two</instanceId></item></instancesSet></item>
      <item><ownerId>999999999999</ownerId><instancesSet><item><instanceId>i-other</instanceId></item></instancesSet></item>
      </reservationSet><nextToken>page-two</nextToken></DescribeInstancesResponse>"#;
    let (record, request) = ec2_page(&resolved_catalog, plan, xml).await?;
    use crate::execution::page::cursor::Cursor;
    let next = Cursor::default()
        .next(plan.pagination(), &record, &http::HeaderMap::new(), 10)?
        .ok_or("XML nextToken did not produce a checkpoint")?;
    let resumed = Cursor::decode(Some(next.cursor.as_bytes()))?;
    let fields = resumed.request_fields(plan.pagination())?;
    assert_eq!(request.method, http::Method::POST);
    let form = std::str::from_utf8(&request.body)?;
    assert!(
        form.split('&')
            .any(|field| field == "Action=DescribeInstances")
    );
    assert_eq!(
        form.split('&')
            .filter(|field| field.starts_with("NextToken="))
            .collect::<Vec<_>>(),
        ["NextToken=page-two"]
    );
    assert_eq!(fields.len(), 1);
    let account = AccountId::parse("123456789012")?;
    let expected = [("i-one", false), ("i-two", false), ("i-other", true)];
    let rows = item_records(&record, plan.items())?;
    assert_eq!(rows.len(), expected.len());
    for (row, (id, foreign)) in rows.iter().zip(expected) {
        assert_eq!(resource_id(row, plan.identity(), None)?.as_str(), id);
        assert_eq!(nested_foreign_owned(row, plan.items(), &account)?, foreign);
    }
    Ok(())
}

async fn ec2_page(
    catalog: &RuntimeCatalog<'_>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    xml: &[u8],
) -> Result<(Record, crate::sdk_test_support::CapturedRequest), Box<dyn std::error::Error>> {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay, invoke, value_from_record};
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("text/xml"),
    );
    let terminal = br#"<DescribeInstancesResponse><reservationSet/></DescribeInstancesResponse>"#;
    let responses = [
        ReplayResponse::new(
            http::StatusCode::OK,
            headers.clone(),
            bytes::Bytes::copy_from_slice(xml),
        ),
        ReplayResponse::new(http::StatusCode::OK, headers, terminal.as_slice()),
    ];
    let mut replay = SdkReplay::new(responses).await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let base = crate::input::root_bindings(plan, None, None)?;
    let first = invoke(
        catalog,
        &context,
        "ec2",
        "DescribeInstances",
        value_from_record(&base)?,
    )
    .await?;
    let cursor = crate::execution::page::cursor::Cursor::default()
        .next(
            plan.pagination(),
            &first.record,
            &http::HeaderMap::new(),
            10,
        )?
        .ok_or("XML nextToken did not produce a checkpoint")?;
    let present_cursor =
        crate::execution::page::cursor::Cursor::decode(Some(cursor.cursor.as_bytes()))?;
    let fields = present_cursor.request_fields(plan.pagination())?;
    let resumed = crate::input::merge_input(&base, &fields)?;
    invoke(
        catalog,
        &context,
        "ec2",
        "DescribeInstances",
        value_from_record(&resumed)?,
    )
    .await?;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .nth(1)
        .ok_or("resumed SDK request absent")?;
    Ok((first.record, request))
}

fn page(value: Value) -> Result<Record, Box<dyn std::error::Error>> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        value,
    )])))?)
}

#[test]
fn explicit_map_entries_preserve_keys_and_full_modeled_values() -> TestResult {
    let member = FieldId::new(2)?;
    let value = Value::Map(BTreeMap::from([(
        Key::Field(member),
        Value::Text("member-value".to_owned()),
    )]));
    let source = page(Value::Map(BTreeMap::from([
        (Key::Name("a".to_owned()), value.clone()),
        (Key::Name("b".to_owned()), value),
    ])))?;
    let rows = item_records(
        &source,
        &ItemPlan::Select {
            path: vec![FieldId::new(1)?].into_boxed_slice(),
            kind: SelectionKind::MapEntries,
        },
    )?;
    assert_eq!(rows.len(), 2);
    let first = rows.first().ok_or("missing first entry")?;
    assert!(matches!(
        first.root().get_name("$key")?,
        Some(ValueRef::Text("a"))
    ));
    assert!(matches!(
        path_value(first.root(), &[member])?,
        Some(ValueRef::Text("member-value"))
    ));
    Ok(())
}

#[test]
fn explicit_map_keys_and_values_support_scalar_items_without_heuristics() -> TestResult {
    let source = page(Value::Map(BTreeMap::from([
        (
            Key::Name("owner-a".to_owned()),
            Value::Text("value-a".to_owned()),
        ),
        (
            Key::Name("owner-b".to_owned()),
            Value::Text("value-b".to_owned()),
        ),
    ])))?;
    let select = |kind| {
        item_records(
            &source,
            &ItemPlan::Select {
                path: vec![FieldId::new(1)?].into_boxed_slice(),
                kind,
            },
        )
    };
    let keys = select(SelectionKind::MapKeys)?;
    let values = select(SelectionKind::MapValues)?;
    assert_eq!(keys.len(), 2);
    assert_eq!(values.len(), 2);
    assert!(matches!(
        path_value(keys.first().ok_or("missing key")?.root(), &[])?,
        Some(ValueRef::Text("owner-a"))
    ));
    assert!(matches!(
        path_value(values.first().ok_or("missing value")?.root(), &[])?,
        Some(ValueRef::Text("value-a"))
    ));
    assert!(select(SelectionKind::List).is_err());
    assert!(select(SelectionKind::Scalar).is_err());
    Ok(())
}

#[test]
fn arn_preference_falls_back_only_for_absence_not_malformed_present_values() -> TestResult {
    let arn = FieldId::new(1)?;
    let name = FieldId::new(2)?;
    let identity = IdentityPlan::Choice(IdentityChoicePlan::PreferArn {
        path: vec![arn].into_boxed_slice(),
        fallback: IdentityLeafPlan::Key(vec![vec![name].into_boxed_slice()].into_boxed_slice()),
        review: "actual ARN wins; reviewed absence fallback".into(),
    });
    let absent = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(name),
        Value::Text("fallback-name".to_owned()),
    )])))?;
    assert_eq!(
        resource_id(&absent, &identity, None)?.as_str(),
        "fallback-name"
    );
    let malformed = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(arn), Value::Text("not-an-arn".to_owned())),
        (Key::Field(name), Value::Text("fallback-name".to_owned())),
    ])))?;
    assert!(resource_id(&malformed, &identity, None).is_err());
    let explicit_null = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(arn), Value::Null),
        (Key::Field(name), Value::Text("fallback-name".to_owned())),
    ])))?;
    assert!(resource_id(&explicit_null, &identity, None).is_err());
    let actual = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(arn),
            Value::Text("arn:aws:lambda:us-east-1:123456789012:function:actual".to_owned()),
        ),
        (Key::Field(name), Value::Text("fallback-name".to_owned())),
    ])))?;
    assert_eq!(
        resource_id(&actual, &identity, None)?.as_str(),
        "arn:aws:lambda:us-east-1:123456789012:function:actual"
    );
    Ok(())
}

#[test]
fn given_lazy_list_with_invalid_later_item_when_consumed_then_valid_prefix_is_not_eagerly_materialized_and_whole_page_still_fails()
-> TestResult {
    let source = page(Value::List(vec![
        Value::Text("first".to_owned()),
        Value::List(Vec::new()),
    ]))?;
    let plan = ItemPlan::Select {
        path: vec![FieldId::new(1)?].into_boxed_slice(),
        kind: SelectionKind::List,
    };
    let (count, mut selected) = item_selection(&source, &plan)?;
    assert_eq!(count, 2);
    let first = selected.next().ok_or("first row absent")??;
    assert!(matches!(
        scalar_item(first.root())?,
        Some(ValueRef::Text("first"))
    ));
    assert!(matches!(
        selected.next(),
        Some(Err(SweepError::Operation(
            "enumeration item is neither a structure nor a scalar"
        )))
    ));
    assert!(item_records(&source, &plan).is_err());
    Ok(())
}

#[test]
fn given_empty_or_non_text_key_maps_when_selected_then_empty_maps_preserve_zero_rows_and_malformed_keys_fail()
-> TestResult {
    let empty = page(Value::Map(BTreeMap::new()))?;
    let malformed = page(Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(2)?),
        Value::Text("not-a-modeled-map-key".to_owned()),
    )])))?;
    for kind in [
        SelectionKind::MapKeys,
        SelectionKind::MapValues,
        SelectionKind::MapEntries,
    ] {
        let plan = ItemPlan::Select {
            path: vec![FieldId::new(1)?].into_boxed_slice(),
            kind,
        };
        let (count, mut selected) = item_selection(&empty, &plan)?;
        assert_eq!(count, 0);
        assert!(selected.next().is_none());
        assert!(item_records(&empty, &plan)?.is_empty());
        assert!(matches!(
            item_records(&malformed, &plan),
            Err(SweepError::Operation("modeled map has a non-text key"))
        ));
    }
    Ok(())
}

#[test]
fn given_map_at_exact_page_limit_or_one_over_when_selected_then_exact_rows_survive_and_oversized_page_is_rejected()
-> TestResult {
    let plan = ItemPlan::Select {
        path: vec![FieldId::new(1)?].into_boxed_slice(),
        kind: SelectionKind::MapValues,
    };
    let mut entries = (0..MAX_PAGE_ITEMS)
        .map(|ordinal| {
            (
                Key::Name(format!("key-{ordinal:06}")),
                Value::Text("value".to_owned()),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let exact = page(Value::Map(entries.clone()))?;
    let (count, _) = item_selection(&exact, &plan)?;
    assert_eq!(count, MAX_PAGE_ITEMS);
    let rows = item_records(&exact, &plan)?;
    assert_eq!(rows.len(), MAX_PAGE_ITEMS);
    assert!(matches!(
        scalar_item(rows.first().ok_or("first map value absent")?.root())?,
        Some(ValueRef::Text("value"))
    ));
    assert!(matches!(
        scalar_item(rows.last().ok_or("last map value absent")?.root())?,
        Some(ValueRef::Text("value"))
    ));
    entries.insert(
        Key::Name("one-over".to_owned()),
        Value::Text("value".to_owned()),
    );
    let oversized = page(Value::Map(entries))?;
    assert!(matches!(
        item_records(&oversized, &plan),
        Err(SweepError::Operation(
            "page exceeds the atomic observation bound"
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn compiled_apprunner_round_trips_list_services_pagination() -> TestResult {
    use inventory_core::catalog::runtime::{RuntimeCatalog, RuntimeProtocol};
    use serde_json::{Value as Json, json};

    const ARN_1: &str =
        "arn:aws:apprunner:us-east-1:123456789012:service/app-one/0123456789abcdef0123456789abcdef";
    const ARN_2: &str =
        "arn:aws:apprunner:us-east-1:123456789012:service/app-two/fedcba9876543210fedcba9876543210";
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("apprunner", "ListServices")
        .ok_or("ListServices absent")?;
    assert_eq!(plan.kind().as_str(), "AWS::AppRunner::Service");
    assert_eq!(plan.protocol(), RuntimeProtocol::AwsJson10);
    let (first, second, request) = apprunner_pages(&catalog, plan).await?;
    assert_eq!(request.method, http::Method::POST);
    assert_eq!(
        request
            .headers
            .get("x-amz-target")
            .and_then(|value| value.to_str().ok()),
        Some("AppRunner.ListServices")
    );
    assert_eq!(
        serde_json::from_slice::<Json>(&request.body)?,
        json!({"MaxResults": 20, "NextToken": "page-two"})
    );
    let next = cursor::Cursor::default()
        .next(plan.pagination(), &first, &http::HeaderMap::new(), 10)?
        .ok_or("first AppRunner page did not produce a cursor")?;
    let resumed = cursor::Cursor::decode(Some(next.cursor.as_bytes()))?;
    assert!(
        resumed
            .next(plan.pagination(), &second, &http::HeaderMap::new(), 10)?
            .is_none()
    );
    for (page, arn) in [(&first, ARN_1), (&second, ARN_2)] {
        let rows = item_records(page, plan.items())?;
        let [row] = rows.as_slice() else {
            return Err("expected exactly one service per fixture page".into());
        };
        assert_eq!(resource_id(row, plan.identity(), None)?.as_str(), arn);
    }
    Ok(())
}

async fn apprunner_pages(
    catalog: &RuntimeCatalog<'_>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
) -> Result<(Record, Record, crate::sdk_test_support::CapturedRequest), Box<dyn std::error::Error>>
{
    use crate::sdk_test_support::{SdkReplay, invoke, value_from_record};
    use serde_json::json;
    let responses = [
        apprunner_response(
            json!({"ServiceSummaryList":[{"ServiceArn":"arn:aws:apprunner:us-east-1:123456789012:service/app-one/0123456789abcdef0123456789abcdef","ServiceName":"app-one","Status":"RUNNING"}],"NextToken":"page-two"}),
        )?,
        apprunner_response(
            json!({"ServiceSummaryList":[{"ServiceArn":"arn:aws:apprunner:us-east-1:123456789012:service/app-two/fedcba9876543210fedcba9876543210","ServiceName":"app-two","Status":"PAUSED"}]}),
        )?,
    ];
    let mut replay = SdkReplay::new(responses).await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let base = crate::input::root_bindings(plan, None, None)?;
    let first = invoke(
        catalog,
        &context,
        "apprunner",
        "ListServices",
        value_from_record(&base)?,
    )
    .await?;
    let resumed = apprunner_resumed_input(plan, &first.record)?;
    let second = invoke(
        catalog,
        &context,
        "apprunner",
        "ListServices",
        value_from_record(&resumed)?,
    )
    .await?;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .nth(1)
        .ok_or("resumed SDK request absent")?;
    Ok((first.record, second.record, request))
}

fn apprunner_response(
    body: serde_json::Value,
) -> Result<crate::sdk_test_support::ReplayResponse, Box<dyn std::error::Error>> {
    use crate::sdk_test_support::ReplayResponse;
    let headers = http::HeaderMap::from_iter([(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.0"),
    )]);
    Ok(ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        serde_json::to_vec(&body)?,
    ))
}

fn apprunner_resumed_input(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    first: &Record,
) -> Result<Record, Box<dyn std::error::Error>> {
    use crate::{execution::page::cursor::Cursor, input::InputField};
    let cursor = Cursor::default()
        .next(plan.pagination(), first, &http::HeaderMap::new(), 10)?
        .ok_or("ListServices did not checkpoint its continuation")?;
    let present_cursor = Cursor::decode(Some(cursor.cursor.as_bytes()))?;
    let page_size = plan
        .pagination()
        .page_size
        .as_ref()
        .ok_or("page size absent")?;
    let mut fields = present_cursor.request_fields(plan.pagination())?;
    fields.push(InputField {
        path: page_size.path.clone(),
        value: page_size.value(),
    });
    Ok(crate::input::merge_input(
        &crate::input::root_bindings(plan, None, None)?,
        &fields,
    )?)
}
