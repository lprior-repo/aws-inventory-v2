use super::*;
use inventory_core::inventory::{Kind, ResourceId};
use std::collections::BTreeMap;

type Node = (String, String, String, String);

struct NameCase {
    operation: &'static str,
    items: &'static str,
    prefix: &'static str,
    kind: &'static str,
    path: &'static str,
}

const CASES: [NameCase; 2] = [
    NameCase {
        operation: "ListCustomMetrics",
        items: "metricNames",
        prefix: "custommetric",
        kind: "AWS::IoT::CustomMetric",
        path: "/custom-metrics",
    },
    NameCase {
        operation: "ListDimensions",
        items: "dimensionNames",
        prefix: "dimension",
        kind: "AWS::IoT::Dimension",
        path: "/dimensions",
    },
];

#[tokio::test]
async fn given_name_only_iot_roots_when_two_pages_resume_then_canonical_graph_nodes_keep_account_and_region()
-> TestResult {
    let catalog = fixture::catalog()?;
    let mut scenario = Scenario::new(&catalog, "iot-name-only-pagination").await?;
    let mut expected = BTreeSet::new();
    for account in ["123456789012", "210987654321"] {
        scenario.account = AccountId::parse(account)?;
        scenario.sweep = SweepId::new(format!("iot-name-only-pagination-{account}"))?;
        for region in ["us-east-1", "eu-west-1"] {
            scenario.home = RegionId::parse(region)?;
            for case in &CASES {
                scenario
                    .seed(fixture::plan(&catalog, "iot", case.operation)?)
                    .await?;
                for name in ["shared", "page-one", "page-two"] {
                    expected.insert((
                        account.to_owned(),
                        region.to_owned(),
                        case.kind.to_owned(),
                        format!("arn:aws:iot:{region}:{account}:{}/{name}", case.prefix),
                    ));
                }
            }
            let mut pages = BTreeSet::new();
            for _ in 0..4 {
                let lease = scenario
                    .store
                    .claim(&scenario.sweep, 1001, 10_000)
                    .await?
                    .ok_or("IoT name page absent")?;
                assert_eq!(lease.scope().service().as_str(), "iot");
                assert_eq!(lease.scope().account(), &scenario.account);
                assert_eq!(
                    lease.scope().region(),
                    &Region::Regional(scenario.home.clone())
                );
                let case = CASES
                    .iter()
                    .find(|case| case.operation == lease.scope().operation().as_str())
                    .ok_or("unexpected IoT content/detail work")?;
                let plan = fixture::plan(&catalog, "iot", case.operation)?;
                let second_page = lease.token().is_some();
                assert!(pages.insert((case.operation, second_page)));
                let (request, wire) = scenario.prepared_request(plan, &lease).await?;
                assert_eq!(wire.method(), http::Method::GET);
                assert!(wire.body().is_empty());
                assert_eq!(wire.uri().path(), case.path);
                let query = wire.uri().query().ok_or("IoT query absent")?;
                let mut actual = query.split('&').collect::<Vec<_>>();
                actual.sort_unstable();
                let mut next_expected = if second_page {
                    vec!["maxResults=250", "nextToken=next-page"]
                } else {
                    vec!["maxResults=250"]
                };
                next_expected.sort_unstable();
                assert_eq!(actual, next_expected);
                let region_id = RegionId::parse(region)?;
                let endpoint = routing::resolve(plan, &region_id)?;
                assert_eq!(
                    http::Uri::try_from(endpoint.url.as_str())?.host(),
                    Some(format!("iot.{region}.amazonaws.com").as_str())
                );
                scenario
                    .apply(
                        &catalog,
                        plan,
                        lease,
                        &request,
                        json_response(case, second_page),
                    )
                    .await?;
            }
            assert_eq!(pages.len(), 4);
            assert!(
                scenario
                    .store
                    .claim(&scenario.sweep, 1001, 10_000)
                    .await?
                    .is_none()
            );
        }
    }
    assert_durable_nodes(scenario, expected).await
}

fn json_response(case: &NameCase, second_page: bool) -> Json {
    let mut fields = serde_json::Map::new();
    fields.insert(
        case.items.to_owned(),
        json!(["shared", if second_page { "page-two" } else { "page-one" }]),
    );
    if !second_page {
        fields.insert("nextToken".to_owned(), json!("next-page"));
    }
    Json::Object(fields)
}

fn name_only_response(
    case: &NameCase,
    fields: &catalog_tool::smithy::Registry,
) -> TestResult<inventory_core::record::Record> {
    use inventory_core::record::{Key, Record, Value};

    let item_field = match case.items {
        "metricNames" => "metricNames",
        "dimensionNames" => "dimensionNames",
        _ => return Err("unexpected IoT name response".into()),
    };
    let field = |name: &str| {
        fields
            .id(name)
            .map(Key::Field)
            .ok_or_else(|| std::io::Error::other(format!("production field {name} absent")))
    };
    Record::encode(&Value::Map(BTreeMap::from([
        (
            field(item_field)?,
            Value::List(vec![
                Value::Text("shared".to_owned()),
                Value::Text("page-one".to_owned()),
            ]),
        ),
        (field("nextToken")?, Value::Text("next-page".to_owned())),
    ])))
    .map_err(Into::into)
}

async fn assert_durable_nodes(scenario: Scenario<'_, '_>, expected: BTreeSet<Node>) -> TestResult {
    drop(scenario.store);
    let store = crate::test_store::open(&scenario.database).await?;
    let reader = crate::test_store::reader(&scenario.database).await?;
    let nodes: Vec<Node> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(nodes.len(), 24);
    assert_eq!(nodes.iter().cloned().collect::<BTreeSet<_>>(), expected);
    let scopes: Vec<Node> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resource_scopes ORDER BY account,region,kind,id",
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(scopes, nodes);
    let facets: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory.resource_facets")
        .fetch_one(&reader)
        .await?;
    assert_eq!(facets, 24);
    for (account, region, kind, id) in nodes {
        let parsed_account = AccountId::parse(&account)?;
        let parsed_region = RegionId::parse(&region)?;
        record::trusted_arn::validate_arn(
            &id,
            Some(&record::IdentityContext {
                account: &parsed_account,
                region: &parsed_region,
            }),
        )?;
        let key = ResourceKey {
            account: parsed_account,
            region: Region::Regional(parsed_region),
            kind: Kind::parse(&kind)?,
            id: ResourceId::parse(&id)?,
        };
        assert!(
            crate::test_store::projection_resource(&store, &key)
                .await?
                .is_some()
        );
    }
    reader.close().await;
    Ok(())
}

#[test]
fn given_native_iot_scalar_names_without_trusted_request_scope_then_identity_fails_closed()
-> TestResult {
    let catalog = fixture::catalog()?;
    for case in &CASES {
        let plan = fixture::plan(&catalog, "iot", case.operation)?;
        let fields = crate::sdk_test_support::production_fields()?;
        let response = name_only_response(case, &fields)?;
        let rows = projected_items(plan, &response)?;
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert!(record::resource_id(&row, plan.identity(), None).is_err());
        }
    }
    Ok(())
}
