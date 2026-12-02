use super::{
    catalog, cli,
    context::Context,
    fixture,
    responses::response,
    server::{Server, TestResult, target},
};
use catalog_tool::overlay::{
    Binding, BindingAlternative, ChildEligibility, ContextSource, FixedValue, MemberPath,
    MissingSelected, OperationName, OverlayClass, RowPredicate, RowValueType,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use serde_json::{Value, json};
const IMPORT_ONE: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01";
const IMPORT_TWO: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/02";
const LIST_TWO: &str = r#"{"ImportSummaryList":[{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01"},{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/02"}]}"#;
const LIST_EMPTY: &str = r#"{"ImportSummaryList":[]}"#;
const DESCRIBE_IMPORT: &str = r#"{"ImportTableDescription":{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01"}}"#;

const GROUP_ONE: &str = "arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-one";
const GROUP_TWO: &str = "arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-two";
const GROUPS_ONE: &str = r#"{"DatasetGroups":[{"DatasetGroupArn":"arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-one"}]}"#;
const GROUPS_EMPTY: &str = r#"{"DatasetGroups":[]}"#;
const FORECASTS_ONE: &str = r#"{"Forecasts":[{"ForecastArn":"arn:aws:forecast:us-east-1:123456789012:forecast/fc-one","DatasetGroupArn":"arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-two"}]}"#;
const PREDICTORS_ONE: &str = r#"{"Predictors":[{"PredictorArn":"arn:aws:forecast:us-east-1:123456789012:predictor/pr-one","DatasetGroupArn":"arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-three"}]}"#;
const DESCRIBE_GROUP: &str = r#"{"DatasetGroupName":"groups-one","DatasetGroupArn":"arn:aws:forecast:us-east-1:123456789012:dataset-group/groups-one"}"#;

#[tokio::test]
async fn given_parent_item_when_probed_then_child_sends_item_and_request_context() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    let (report, requests) = run(&bytes, response).await?;
    assert_eq!(targets(&requests)?, ["ListParents0", "ListChildren"]);
    assert_eq!(
        body(requests.get(1).ok_or("child not called")?)?,
        json!({"OrganizationId":"org-0", "EntityId":"one", "Regions":["us-east-1"]})
    );
    assert_row(&report, "bindings ListChildren awsJson1_1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_parent_without_items_when_probed_then_child_has_no_parent_items() -> TestResult {
    let bindings = bindings_from("ListParents1")?;
    let bytes = fixture::compiled(2, move |child| child.bind.extend(bindings))?;
    for (reply, outcome) in [
        ((200, r#"{"Items":[]}"#), "empty"),
        ((400, UNSUPPORTED), UNSUPPORTED_OUTCOME),
        (DENIED, DENIED_OUTCOME),
    ] {
        let (report, requests) = run(&bytes, |request| match target(request)? {
            "ListParents1" => Ok(reply),
            _ => response(request),
        })
        .await?;
        assert_eq!(sorted_targets(&requests)?, ["ListParents0", "ListParents1"]);
        assert_row(
            &report,
            &format!("bindings ListParents1 awsJson1_1 {outcome}"),
        );
        assert_row(
            &report,
            "bindings ListChildren awsJson1_1 skipped child no parent items",
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_ineligible_first_parent_item_when_probed_then_default_admits_the_next_item()
-> TestResult {
    let eligibility = ChildEligibility {
        operation: OperationName::new("ListParents0")?,
        predicate: RowPredicate::SelectedRequestEquals {
            selected: MemberPath::new("Id")?,
            request: MemberPath::new("OrganizationId")?,
            value_type: RowValueType::String,
            missing: MissingSelected::Reject,
        },
    };
    let bytes = fixture::compiled(1, move |child| child.row_policy.child = Some(eligibility))?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListParents0" => Ok((200, r#"{"Items":[{"Id":"pending"},{"Id":"org-0"}]}"#)),
        _ => response(request),
    })
    .await?;
    assert_eq!(targets(&requests)?, ["ListParents0", "ListChildren"]);
    assert_eq!(
        body(requests.get(1).ok_or("child not called")?)?,
        json!({"OrganizationId":"org-0", "EntityId":"org-0", "Regions":["us-east-1"]})
    );
    assert_row(&report, "bindings ListParents0 awsJson1_1 items 2");
    assert_row(&report, "bindings ListChildren awsJson1_1 items 1");
    Ok(())
}

const UNSUPPORTED: &str = r#"{"__type":"UnsupportedOperation"}"#;
const UNSUPPORTED_OUTCOME: &str = "unsupported API executor error: provider does not support this type: AWS service failure: NotSupported (UnsupportedOperation)";
const DENIED: (u16, &str) = (403, "not a JSON error");
const DENIED_OUTCOME: &str = "failed denied API executor error: access denied: HTTP 403 Forbidden: invalid response: service error JSON is not an object";

#[tokio::test]
async fn given_child_http_errors_when_probed_then_unsupported_and_denied_are_distinct() -> TestResult
{
    let bytes = fixture::compiled(1, |_| {})?;
    for (reply, outcome, totals) in [
        (
            (400, UNSUPPORTED),
            UNSUPPORTED_OUTCOME,
            "total unsupported 1",
        ),
        (DENIED, DENIED_OUTCOME, "total failed 1"),
    ] {
        let (report, requests) = run(&bytes, |request| match target(request)? {
            "ListChildren" => Ok(reply),
            _ => response(request),
        })
        .await?;
        assert_eq!(targets(&requests)?, ["ListParents0", "ListChildren"]);
        assert_row(
            &report,
            &format!("bindings ListChildren awsJson1_1 {outcome}"),
        );
        assert_row(&report, totals);
    }
    Ok(())
}

#[tokio::test]
async fn given_three_sample_slots_and_two_items_when_probed_then_both_distinct_children_are_called()
-> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    let (report, requests) = cli::run(&bytes, &["--child-samples", "3"], response).await?;
    assert_eq!(
        targets(&requests)?,
        ["ListParents0", "ListChildren", "ListChildren"]
    );
    let mut children = requests
        .iter()
        .skip(1)
        .map(|request| body(request))
        .collect::<TestResult<Vec<_>>>()?;
    children.sort_by(|left, right| {
        left.get("EntityId")
            .and_then(Value::as_str)
            .cmp(&right.get("EntityId").and_then(Value::as_str))
    });
    assert_eq!(
        children,
        [
            json!({"OrganizationId":"org-0", "EntityId":"one", "Regions":["us-east-1"]}),
            json!({"OrganizationId":"org-0", "EntityId":"two", "Regions":["us-east-1"]})
        ]
    );
    assert_row(&report, "bindings ListChildren awsJson1_1 items 2");
    Ok(())
}

#[tokio::test]
async fn given_two_producers_with_items_when_probed_then_default_admits_one_request_for_the_operation()
-> TestResult {
    let bytes = fixture::compiled(2, |_| {})?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListParents1" => Ok((200, r#"{"Items":[{"Id":"other"}]}"#)),
        _ => response(request),
    })
    .await?;
    assert_eq!(
        sorted_targets(&requests)?,
        ["ListChildren", "ListParents0", "ListParents1"]
    );
    assert_eq!(
        body(requests.last().ok_or("child not called")?)?,
        json!({"OrganizationId":"org-0", "EntityId":"one", "Regions":["us-east-1"]})
    );
    assert_row(&report, "bindings ListChildren awsJson1_1 items 1");
    assert_row(&report, "bindings ListParents1 awsJson1_1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_one_failed_sibling_when_probed_then_successful_sibling_still_feeds_grandchild()
-> TestResult {
    let bytes = siblings()?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListParents1" => Ok(DENIED),
        "ListParents2" => Ok((200, r#"{"Items":[{"Id":"grandchild"}]}"#)),
        _ => response(request),
    })
    .await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "ListChildren",
            "ListParents0",
            "ListParents1",
            "ListParents2"
        ]
    );
    assert_eq!(
        target(requests.first().ok_or("root not called")?)?,
        "ListParents0"
    );
    let grandchild = requests.last().ok_or("grandchild not called")?;
    assert_eq!(target(grandchild)?, "ListParents2");
    assert_eq!(
        body(grandchild)?,
        json!({"OrganizationId":"org-0", "EntityId":"child", "Regions":["us-east-1"]})
    );
    assert_row(
        &report,
        &format!("bindings ListParents1 awsJson1_1 {DENIED_OUTCOME}"),
    );
    assert_row(&report, "bindings ListChildren awsJson1_1 items 1");
    assert_row(&report, "bindings ListParents2 awsJson1_1 items 1");
    assert_row(
        &report,
        "protocol awsJson1_1 items 3 empty 0 unsupported 0 failed 1 skipped-child 0",
    );
    assert_row(&report, "total failed 1");
    Ok(())
}

fn siblings() -> TestResult<Vec<u8>> {
    let org = MemberPath::new("OrganizationId")?;
    let failing = FixedValue::String("org-1".into());
    let surviving_child = FixedValue::String("org-2".into());
    let failed_sibling_bindings = bindings_from("ListParents0")?;
    let grandchild_bindings = bindings_from("ListChildren")?;
    let child_bindings = bindings_from("ListParents0")?;
    fixture::compiled_with_parents(
        3,
        move |parent| {
            let bindings = match parent.fixed.get(&org) {
                Some(value) if *value == failing => &failed_sibling_bindings,
                Some(value) if *value == surviving_child => &grandchild_bindings,
                _ => return,
            };
            parent.class = Some(OverlayClass::Expand);
            parent.fixed.clear();
            parent.bind.extend(bindings.clone());
        },
        move |plan| plan.bind.extend(child_bindings),
    )
}

pub(super) fn assert_row(report: &str, row: &str) {
    assert!(
        report.lines().any(|line| line == row),
        "missing {row:?} from:\n{report}"
    );
}

fn sorted_targets(requests: &[String]) -> TestResult<Vec<&str>> {
    let mut values = targets(requests)?;
    values.sort_unstable();
    Ok(values)
}

#[tokio::test]
async fn given_a_failing_child_sample_when_probed_then_other_samples_still_run() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    let (report, requests) = cli::run(&bytes, &["--child-samples", "2"], |request| {
        if target(request)? == "ListChildren"
            && body(request)?.get("EntityId") == Some(&json!("one"))
        {
            return Ok(DENIED);
        }
        response(request)
    })
    .await?;
    assert_eq!(
        targets(&requests)?,
        ["ListParents0", "ListChildren", "ListChildren"]
    );
    assert!(
        requests
            .iter()
            .any(|request| request.contains(r#""EntityId":"two""#))
    );
    assert_row(
        &report,
        &format!("bindings ListChildren awsJson1_1 {DENIED_OUTCOME}"),
    );
    Ok(())
}

#[tokio::test]
async fn given_child_items_when_probed_then_grandchild_sends_item_and_ancestry() -> TestResult {
    let bytes = chain("ListParents0")?;
    let (report, requests) = run(&bytes, response).await?;
    assert_eq!(
        targets(&requests)?,
        ["ListParents0", "ListChildren", "ListParents1"]
    );
    assert_eq!(
        body(requests.get(2).ok_or("grandchild not called")?)?,
        json!({"OrganizationId":"org-0", "EntityId":"child", "Regions":["us-east-1"]})
    );
    assert_row(&report, "bindings ListParents1 awsJson1_1 empty");
    Ok(())
}

#[tokio::test]
async fn given_empty_child_page_when_probed_then_no_pagination_or_grandchild_request_is_sent()
-> TestResult {
    for (context_source, reason) in [
        ("ListChildren", "no parent items"),
        (
            "ListParents0",
            "no sampled parent item satisfies all bindings and row eligibility",
        ),
    ] {
        let bytes = chain(context_source)?;
        let (report, requests) = run(&bytes, |request| match target(request)? {
            "ListChildren" => Ok((200, r#"{"Items":[],"NextToken":"do-not-fetch"}"#)),
            _ => response(request),
        })
        .await?;
        assert_eq!(targets(&requests)?, ["ListParents0", "ListChildren"]);
        assert_row(
            &report,
            &format!("bindings ListParents1 awsJson1_1 skipped child {reason}"),
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_independent_producers_when_probed_then_inputs_are_not_spliced() -> TestResult {
    let entity = MemberPath::new("EntityId")?;
    let org = MemberPath::new("OrganizationId")?;
    let first = from("ListParents0")?;
    let second = from("ListParents1")?;
    let bytes = fixture::compiled(2, move |child| {
        child.bind.insert(entity, first);
        child.bind.insert(org, second);
    })?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListParents1" => Ok((200, r#"{"Items":[{"Id":"unrelated"}]}"#)),
        _ => response(request),
    })
    .await?;
    assert_eq!(sorted_targets(&requests)?, ["ListParents0", "ListParents1"]);
    assert_row(
        &report,
        "bindings ListChildren awsJson1_1 skipped child no sampled parent item satisfies all bindings and row eligibility",
    );
    Ok(())
}

fn chain(context_source: &str) -> TestResult<Vec<u8>> {
    let child = bindings_from("ListParents0")?;
    let org = MemberPath::new("OrganizationId")?;
    let second_parent = catalog_tool::overlay::FixedValue::String("org-1".into());
    let grandchild = [
        (MemberPath::new("EntityId")?, from("ListChildren")?),
        (org.clone(), request_from(context_source)?),
    ];
    fixture::compiled_with_parents(
        2,
        move |parent| {
            if parent.fixed.get(&org) == Some(&second_parent) {
                parent.class = Some(OverlayClass::Expand);
                parent.fixed.clear();
                parent.bind.extend(grandchild.clone());
            }
        },
        move |plan| plan.bind.extend(child),
    )
}

fn bindings_from(operation: &str) -> TestResult<[(MemberPath, Binding); 2]> {
    Ok([
        (MemberPath::new("EntityId")?, from(operation)?),
        (MemberPath::new("OrganizationId")?, request_from(operation)?),
    ])
}

fn from(operation: &str) -> TestResult<Binding> {
    Ok(Binding::From {
        operation: OperationName::new(operation)?,
        path: MemberPath::selected("Id")?,
    })
}

fn request_from(operation: &str) -> TestResult<Binding> {
    Ok(Binding::Context {
        operation: OperationName::new(operation)?,
        source: ContextSource::Request,
        path: MemberPath::new("OrganizationId")?,
    })
}

async fn run(
    bytes: &[u8],
    respond: impl Fn(&str) -> TestResult<(u16, &'static str)>,
) -> TestResult<(String, Vec<String>)> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    server.capture_with(context.report(&catalog), respond).await
}

fn targets(requests: &[String]) -> TestResult<Vec<&str>> {
    requests.iter().map(|request| target(request)).collect()
}

fn body(request: &str) -> TestResult<Value> {
    let (_, json) = request
        .split_once("\r\n\r\n")
        .ok_or("request has no body")?;
    Ok(serde_json::from_str(json)?)
}

#[tokio::test]
async fn given_parent_items_when_probed_then_child_uses_first_item() -> TestResult {
    let bytes = dynamodb_catalog()?;
    let (report, requests) = run(&bytes, dynamodb).await?;
    assert_eq!(targets(&requests)?, ["ListImports", "DescribeImport"]);
    assert_eq!(
        body(requests.get(1).ok_or("child not called")?)?,
        json!({"ImportArn": IMPORT_ONE})
    );
    assert_row(&report, "dynamodb DescribeImport awsJson1_0 items 1");
    Ok(())
}

#[tokio::test]
async fn given_parent_without_items_when_probed_then_child_is_skipped() -> TestResult {
    let bytes = dynamodb_catalog()?;
    for (reply, outcome) in [
        ((200, LIST_EMPTY), "empty"),
        ((400, UNSUPPORTED), UNSUPPORTED_OUTCOME),
        (DENIED, DENIED_OUTCOME),
    ] {
        let (report, requests) = run(&bytes, |request| match target(request)? {
            "ListImports" => Ok(reply),
            _ => dynamodb(request),
        })
        .await?;
        assert_eq!(targets(&requests)?, ["ListImports"]);
        assert_row(
            &report,
            &format!("dynamodb ListImports awsJson1_0 {outcome}"),
        );
        assert_row(
            &report,
            "dynamodb DescribeImport awsJson1_0 skipped child no parent items",
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_dynamodb_child_http_errors_when_probed_then_unsupported_and_denied_are_distinct()
-> TestResult {
    let bytes = dynamodb_catalog()?;
    for (reply, outcome, totals) in [
        (
            (400, UNSUPPORTED),
            UNSUPPORTED_OUTCOME,
            "total unsupported 1",
        ),
        (DENIED, DENIED_OUTCOME, "total failed 1"),
    ] {
        let (report, requests) = run(&bytes, |request| match target(request)? {
            "DescribeImport" => Ok(reply),
            _ => dynamodb(request),
        })
        .await?;
        assert_eq!(targets(&requests)?, ["ListImports", "DescribeImport"]);
        assert_row(
            &report,
            &format!("dynamodb DescribeImport awsJson1_0 {outcome}"),
        );
        assert_row(&report, totals);
    }
    Ok(())
}

#[tokio::test]
async fn given_three_sample_slots_and_two_items_when_probed_then_both_children_are_called()
-> TestResult {
    let bytes = dynamodb_catalog()?;
    let (report, requests) = cli::run(&bytes, &["--child-samples", "3"], dynamodb).await?;
    assert_eq!(
        targets(&requests)?,
        ["ListImports", "DescribeImport", "DescribeImport"]
    );
    let mut children = requests
        .iter()
        .skip(1)
        .map(|request| body(request))
        .collect::<TestResult<Vec<_>>>()?;
    children.sort_by(|left, right| {
        left.get("ImportArn")
            .and_then(Value::as_str)
            .cmp(&right.get("ImportArn").and_then(Value::as_str))
    });
    assert_eq!(
        children,
        [
            json!({"ImportArn": IMPORT_ONE}),
            json!({"ImportArn": IMPORT_TWO})
        ]
    );
    assert_row(&report, "dynamodb DescribeImport awsJson1_0 items 2");
    Ok(())
}

#[tokio::test]
async fn given_dynamodb_failing_child_sample_when_probed_then_other_samples_still_run() -> TestResult
{
    let bytes = dynamodb_catalog()?;
    let (report, requests) = cli::run(&bytes, &["--child-samples", "2"], |request| {
        if target(request)? == "DescribeImport"
            && body(request)?.get("ImportArn") == Some(&json!(IMPORT_ONE))
        {
            return Ok(DENIED);
        }
        dynamodb(request)
    })
    .await?;
    assert_eq!(
        targets(&requests)?,
        ["ListImports", "DescribeImport", "DescribeImport"]
    );
    assert!(requests.iter().any(|request| request.contains(IMPORT_TWO)));
    assert_row(
        &report,
        &format!("dynamodb DescribeImport awsJson1_0 {DENIED_OUTCOME}"),
    );
    Ok(())
}

#[tokio::test]
async fn given_two_producers_with_items_when_probed_then_first_producer_feeds_one_child_request()
-> TestResult {
    let bytes = forecast_catalog()?;
    let (report, requests) = run(&bytes, forecast_reply(GROUPS_ONE)).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "DescribeDatasetGroup",
            "ListDatasetGroups",
            "ListForecasts",
            "ListPredictors"
        ]
    );
    assert_eq!(
        body(request_for(&requests, "DescribeDatasetGroup")?)?,
        json!({"DatasetGroupArn": GROUP_ONE})
    );
    assert_row(&report, "forecast DescribeDatasetGroup awsJson1_1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_first_producer_without_items_when_probed_then_next_producer_feeds_child()
-> TestResult {
    let bytes = forecast_catalog()?;
    let (report, requests) = run(&bytes, forecast_reply(GROUPS_EMPTY)).await?;
    assert_eq!(
        body(request_for(&requests, "DescribeDatasetGroup")?)?,
        json!({"DatasetGroupArn": GROUP_TWO})
    );
    assert_row(&report, "forecast ListDatasetGroups awsJson1_1 empty");
    assert_row(&report, "forecast DescribeDatasetGroup awsJson1_1 items 1");
    Ok(())
}

fn dynamodb_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "dynamodb",
        "dynamodb",
        "2012-08-10",
        &["ListImports", "DescribeImport"],
        |operation, plan| {
            if operation == "DescribeImport" {
                plan.bind.insert(
                    MemberPath::new("ImportArn")?,
                    Binding::From {
                        operation: OperationName::new("ListImports")?,
                        path: MemberPath::selected("ImportArn")?,
                    },
                );
            }
            Ok(())
        },
    )
}

fn forecast_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "forecast",
        "forecast",
        "2018-06-26",
        &[
            "ListDatasetGroups",
            "ListForecasts",
            "ListPredictors",
            "DescribeDatasetGroup",
        ],
        |operation, plan| {
            if operation == "DescribeDatasetGroup" {
                plan.class = Some(OverlayClass::Expand);
                plan.defer_reason = None;
                plan.bind.insert(
                    MemberPath::new("DatasetGroupArn")?,
                    group_alternatives(&["ListDatasetGroups", "ListForecasts", "ListPredictors"])?,
                );
            }
            Ok(())
        },
    )
}

fn group_alternatives(producers: &[&str]) -> TestResult<Binding> {
    let alternatives = producers
        .iter()
        .map(|operation| -> TestResult<BindingAlternative> {
            Ok(BindingAlternative {
                operation: OperationName::new(operation)?,
                source: ContextSource::SelectedItem,
                path: MemberPath::selected("DatasetGroupArn")?,
            })
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(Binding::FromAny(alternatives))
}

fn dynamodb(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListImports" => Ok((200, LIST_TWO)),
        "DescribeImport" => Ok((200, DESCRIBE_IMPORT)),
        _ => Err("unexpected dynamodb operation".into()),
    }
}

fn forecast_reply(groups: &'static str) -> impl Fn(&str) -> TestResult<(u16, &'static str)> {
    move |request| match target(request)? {
        "ListDatasetGroups" => Ok((200, groups)),
        "ListForecasts" => Ok((200, FORECASTS_ONE)),
        "ListPredictors" => Ok((200, PREDICTORS_ONE)),
        "DescribeDatasetGroup" => Ok((200, DESCRIBE_GROUP)),
        _ => Err("unexpected forecast operation".into()),
    }
}

fn request_for<'a>(requests: &'a [String], operation: &str) -> TestResult<&'a str> {
    for request in requests {
        if target(request)? == operation {
            return Ok(request.as_str());
        }
    }
    Err(format!("{operation} not called").into())
}

const ECS_CLUSTER: &str = "arn:aws:ecs:us-east-1:123456789012:cluster/c1";
const ECS_DAEMON: &str = "arn:aws:ecs:us-east-1:123456789012:daemon/d1";
const POOL: &str = "pool-1";
const POLICY: &str = "policy-1";
const SSO_INSTANCE: &str = "arn:aws:sso:::instance/ssoins-1";
const SSO_PERMISSION_SET: &str = "arn:aws:sso:::permissionSet/ssoins-1/ps-1";

fn ecs_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "ecs",
        "ecs",
        "2014-11-13",
        &["ListClusters", "ListDaemons", "DescribeDaemon"],
        |_, _| Ok(()),
    )
}

fn ecs(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListClusters" => Ok((
            200,
            r#"{"clusterArns":["arn:aws:ecs:us-east-1:123456789012:cluster/c1"]}"#,
        )),
        "ListDaemons" => Ok((
            200,
            r#"{"daemonSummariesList":[{"daemonArn":"arn:aws:ecs:us-east-1:123456789012:daemon/d1"}]}"#,
        )),
        "DescribeDaemon" => Ok((
            200,
            r#"{"daemon":{"daemonArn":"arn:aws:ecs:us-east-1:123456789012:daemon/d1"}}"#,
        )),
        _ => Err("unexpected ecs operation".into()),
    }
}

fn cognito_chain_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "cognito-identity-provider",
        "cognito-identity-provider",
        "2016-04-18",
        &[
            "ListUserPools",
            "ListCIMDPolicies",
            "ListClientMetadataURLs",
        ],
        |_, _| Ok(()),
    )
}

fn cognito_chain(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListUserPools" => Ok((200, r#"{"UserPools":[{"Id":"pool-1"}]}"#)),
        "ListCIMDPolicies" => Ok((200, r#"{"CIMDPolicies":[{"CIMDPolicyId":"policy-1"}]}"#)),
        "ListClientMetadataURLs" => Ok((
            200,
            r#"{"ClientMetadataURLs":["https://example.com/client.json"]}"#,
        )),
        _ => Err("unexpected cognito operation".into()),
    }
}

fn sso_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "sso-admin",
        "sso-admin",
        "2020-07-20",
        &[
            "ListInstances",
            "ListPermissionSets",
            "ListAccountsForProvisionedPermissionSet",
            "ListAccountAssignments",
        ],
        |_, _| Ok(()),
    )
}

fn sso(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListInstances" => Ok((
            200,
            r#"{"Instances":[{"InstanceArn":"arn:aws:sso:::instance/ssoins-1"}]}"#,
        )),
        "ListPermissionSets" => Ok((
            200,
            r#"{"PermissionSets":["arn:aws:sso:::permissionSet/ssoins-1/ps-1"]}"#,
        )),
        "ListAccountsForProvisionedPermissionSet" => {
            Ok((200, r#"{"AccountIds":["123456789012"]}"#))
        }
        "ListAccountAssignments" => Ok((200, r#"{"AccountAssignments":[]}"#)),
        _ => Err("unexpected sso-admin operation".into()),
    }
}

#[tokio::test]
async fn given_ecs_cluster_chain_when_probed_then_daemon_describe_gets_daemon_arn() -> TestResult {
    let bytes = ecs_catalog()?;
    let (report, requests) = run(&bytes, ecs).await?;
    assert_eq!(
        targets(&requests)?,
        ["ListClusters", "ListDaemons", "DescribeDaemon"]
    );
    assert_eq!(
        body(request_for(&requests, "ListDaemons")?)?,
        json!({"clusterArn": ECS_CLUSTER, "maxResults": 100})
    );
    assert_eq!(
        body(request_for(&requests, "DescribeDaemon")?)?,
        json!({"daemonArn": ECS_DAEMON})
    );
    assert_row(&report, "ecs ListClusters awsJson1_1 items 1");
    assert_row(&report, "ecs ListDaemons awsJson1_1 items 1");
    assert_row(&report, "ecs DescribeDaemon awsJson1_1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_cognito_pool_chain_when_probed_then_grandchild_gets_policy_and_pool() -> TestResult {
    let bytes = cognito_chain_catalog()?;
    let (report, requests) = run(&bytes, cognito_chain).await?;
    assert_eq!(
        targets(&requests)?,
        [
            "ListUserPools",
            "ListCIMDPolicies",
            "ListClientMetadataURLs"
        ]
    );
    assert_eq!(
        body(request_for(&requests, "ListCIMDPolicies")?)?,
        json!({"UserPoolId": POOL})
    );
    assert_eq!(
        body(request_for(&requests, "ListClientMetadataURLs")?)?,
        json!({"UserPoolId": POOL, "CIMDPolicyId": POLICY})
    );
    assert_row(
        &report,
        "cognito-identity-provider ListClientMetadataURLs awsJson1_1 items 1",
    );
    Ok(())
}

#[tokio::test]
async fn given_sso_instance_chain_when_probed_then_assignments_get_instance_and_permission_set()
-> TestResult {
    let bytes = sso_catalog()?;
    let (report, requests) = run(&bytes, sso).await?;
    assert_eq!(
        targets(&requests)?,
        [
            "ListInstances",
            "ListPermissionSets",
            "ListAccountsForProvisionedPermissionSet",
            "ListAccountAssignments",
        ]
    );
    assert_eq!(
        body(request_for(
            &requests,
            "ListAccountsForProvisionedPermissionSet"
        )?)?,
        json!({"InstanceArn": SSO_INSTANCE, "PermissionSetArn": SSO_PERMISSION_SET})
    );
    assert_eq!(
        body(request_for(&requests, "ListAccountAssignments")?)?,
        json!({"AccountId": "123456789012", "InstanceArn": SSO_INSTANCE, "PermissionSetArn": SSO_PERMISSION_SET})
    );
    assert_row(
        &report,
        "sso-admin ListAccountAssignments awsJson1_1 items 0",
    );
    Ok(())
}
