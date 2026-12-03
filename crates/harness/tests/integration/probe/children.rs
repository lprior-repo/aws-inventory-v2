use super::{
    catalog, cli,
    context::Context,
    server::{Server, TestResult, target},
};
use catalog_tool::overlay::{
    Binding, ChildEligibility, ContextSource, MemberPath, OperationName, RowOperand, RowPredicate,
    RowValueType,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use serde_json::{Value, json};
const IMPORT_ONE: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01";
const IMPORT_TWO: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/02";
const TABLE: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/orders";
const LIST_TWO: &str = r#"{"ImportSummaryList":[{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01"},{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/02"}]}"#;
const LIST_EMPTY: &str = r#"{"ImportSummaryList":[]}"#;
const LIST_OTHER_TABLE_FIRST: &str = r#"{"ImportSummaryList":[{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01","TableArn":"arn:aws:dynamodb:us-east-1:123456789012:table/other"},{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/02","TableArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders"}]}"#;
const DESCRIBE_IMPORT: &str = r#"{"ImportTableDescription":{"ImportArn":"arn:aws:dynamodb:us-east-1:123456789012:table/orders/import/01"}}"#;

const ORGANIZATIONS: &str = r#"{"OrganizationSummaries":[{"OrganizationId":"org-1"}]}"#;
const USERS_ONE: &str = r#"{"Users":[{"Id":"user-1"}]}"#;
const USERS_EMPTY: &str = r#"{"Users":[]}"#;
const GROUPS_ONE: &str = r#"{"Groups":[{"Id":"group-1"}]}"#;
const RESOURCES_EMPTY: &str = r#"{"Resources":[]}"#;
const ALIASES_EMPTY: &str = r#"{"Aliases":[]}"#;

#[tokio::test]
async fn given_ineligible_first_import_when_probed_then_default_admits_the_next_import()
-> TestResult {
    let bytes = dynamodb_eligibility_catalog()?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListImports" => Ok((200, LIST_OTHER_TABLE_FIRST)),
        _ => dynamodb(request),
    })
    .await?;
    assert_eq!(targets(&requests)?, ["ListImports", "DescribeImport"]);
    assert_eq!(
        body(requests.get(1).ok_or("child not called")?)?,
        json!({"ImportArn": IMPORT_TWO})
    );
    assert_row(&report, "dynamodb ListImports awsJson1_0 items 2");
    assert_row(&report, "dynamodb DescribeImport awsJson1_0 items 1");
    Ok(())
}

fn dynamodb_eligibility_catalog() -> TestResult<Vec<u8>> {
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
                plan.row_policy.child = Some(ChildEligibility {
                    operation: OperationName::new("ListImports")?,
                    predicate: RowPredicate::StringIn {
                        operand: RowOperand {
                            source: ContextSource::SelectedItem,
                            path: MemberPath::selected("TableArn")?,
                            value_type: RowValueType::String,
                        },
                        values: vec![TABLE.into()],
                    },
                });
            }
            Ok(())
        },
    )
}

const UNSUPPORTED: &str = r#"{"__type":"UnsupportedOperation"}"#;
const UNSUPPORTED_OUTCOME: &str = "unsupported API executor error: provider does not support this type: AWS service failure: NotSupported (UnsupportedOperation)";
const DENIED: (u16, &str) = (403, "not a JSON error");
const DENIED_OUTCOME: &str = "failed denied API executor error: access denied: HTTP 403 Forbidden: invalid response: service error JSON is not an object";

#[tokio::test]
async fn given_one_failed_producer_when_probed_then_successful_producer_still_feeds_child()
-> TestResult {
    let bytes = workmail_catalog()?;
    let reply = workmail_reply(USERS_ONE, GROUPS_ONE);
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListUsers" => Ok(DENIED),
        _ => reply(request),
    })
    .await?;
    assert_eq!(
        body(request_for(&requests, "ListAliases")?)?["EntityId"],
        json!("group-1")
    );
    assert_row(
        &report,
        &format!("workmail ListUsers awsJson1_1 {DENIED_OUTCOME}"),
    );
    assert_row(&report, "workmail ListGroups awsJson1_1 items 1");
    assert_row(&report, "total failed 1");
    Ok(())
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
async fn given_empty_daemon_page_when_probed_then_no_pagination_or_describe_is_sent() -> TestResult
{
    let bytes = ecs_catalog()?;
    let (report, requests) = run(&bytes, |request| match target(request)? {
        "ListDaemons" => Ok((
            200,
            r#"{"daemonSummariesList":[],"nextToken":"do-not-fetch"}"#,
        )),
        _ => ecs(request),
    })
    .await?;
    assert_eq!(targets(&requests)?, ["ListClusters", "ListDaemons"]);
    assert_row(
        &report,
        "ecs DescribeDaemon awsJson1_1 skipped child no parent items",
    );
    Ok(())
}

#[tokio::test]
async fn given_independent_producers_when_probed_then_inputs_are_not_spliced() -> TestResult {
    let bytes = workmail_independent_catalog()?;
    let (report, requests) = run(&bytes, workmail_reply(USERS_ONE, GROUPS_ONE)).await?;
    assert!(!targets(&requests)?.contains(&"ListAliases"));
    assert_row(
        &report,
        "workmail ListAliases awsJson1_1 skipped child no sampled parent item satisfies all bindings and row eligibility",
    );
    Ok(())
}

fn workmail_independent_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "workmail",
        "workmail",
        "2017-10-01",
        &[
            "ListOrganizations",
            "ListUsers",
            "ListGroups",
            "ListResources",
            "ListAliases",
        ],
        |operation, plan| {
            if operation == "ListAliases" {
                plan.bind.insert(
                    MemberPath::new("EntityId")?,
                    Binding::From {
                        operation: OperationName::new("ListUsers")?,
                        path: MemberPath::selected("Id")?,
                    },
                );
                plan.bind.insert(
                    MemberPath::new("OrganizationId")?,
                    Binding::From {
                        operation: OperationName::new("ListGroups")?,
                        path: MemberPath::selected("Id")?,
                    },
                );
            }
            Ok(())
        },
    )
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
    let bytes = workmail_catalog()?;
    let (report, requests) = run(&bytes, workmail_reply(USERS_ONE, GROUPS_ONE)).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "ListAliases",
            "ListGroups",
            "ListOrganizations",
            "ListResources",
            "ListUsers"
        ]
    );
    let entity = body(request_for(&requests, "ListAliases")?)?["EntityId"].clone();
    assert!(
        entity == json!("user-1") || entity == json!("group-1"),
        "child fed from an unexpected producer: {entity}"
    );
    assert_row(&report, "workmail ListUsers awsJson1_1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_first_producer_without_items_when_probed_then_next_producer_feeds_child()
-> TestResult {
    let bytes = workmail_catalog()?;
    let (report, requests) = run(&bytes, workmail_reply(USERS_EMPTY, GROUPS_ONE)).await?;
    assert_eq!(
        body(request_for(&requests, "ListAliases")?)?["EntityId"],
        json!("group-1")
    );
    assert_row(&report, "workmail ListUsers awsJson1_1 empty");
    assert_row(&report, "workmail ListGroups awsJson1_1 items 1");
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

fn workmail_catalog() -> TestResult<Vec<u8>> {
    catalog::compile(
        "workmail",
        "workmail",
        "2017-10-01",
        &[
            "ListOrganizations",
            "ListUsers",
            "ListGroups",
            "ListResources",
            "ListAliases",
        ],
        |_, _| Ok(()),
    )
}

fn dynamodb(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListImports" => Ok((200, LIST_TWO)),
        "DescribeImport" => Ok((200, DESCRIBE_IMPORT)),
        _ => Err("unexpected dynamodb operation".into()),
    }
}

fn workmail_reply(
    users: &'static str,
    groups: &'static str,
) -> impl Fn(&str) -> TestResult<(u16, &'static str)> {
    move |request| match target(request)? {
        "ListOrganizations" => Ok((200, ORGANIZATIONS)),
        "ListUsers" => Ok((200, users)),
        "ListGroups" => Ok((200, groups)),
        "ListResources" => Ok((200, RESOURCES_EMPTY)),
        "ListAliases" => Ok((200, ALIASES_EMPTY)),
        _ => Err("unexpected workmail operation".into()),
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
            r#"{"ClientMetadataURLs":[{"url":"https://example.com/client.json"}]}"#,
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
        json!({"UserPoolId": POOL, "MaxResults": 60})
    );
    assert_eq!(
        body(request_for(&requests, "ListClientMetadataURLs")?)?,
        json!({"UserPoolId": POOL, "CIMDPolicyId": POLICY, "MaxResults": 60})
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
        json!({"InstanceArn": SSO_INSTANCE, "PermissionSetArn": SSO_PERMISSION_SET, "MaxResults": 100})
    );
    assert_eq!(
        body(request_for(&requests, "ListAccountAssignments")?)?,
        json!({"AccountId": "123456789012", "InstanceArn": SSO_INSTANCE, "PermissionSetArn": SSO_PERMISSION_SET, "MaxResults": 100})
    );
    assert_row(&report, "sso-admin ListAccountAssignments awsJson1_1 empty");
    Ok(())
}
