use super::*;
use std::time::Duration;

#[path = "../../../../catalog-tool/tests/support/bindings.rs"]
pub(super) mod fixture;
#[path = "../../../tests/integration/probe/server.rs"]
mod server;
#[path = "../../../../catalog-tool/tests/support/service_fixture.rs"]
pub(super) mod service_fixture;
use server::{Server, TestResult};
#[path = "../../../tests/integration/probe/context.rs"]
mod context;
use context::Context;
#[path = "../../../tests/integration/probe/catalog.rs"]
mod catalog;

const PAIR: &str = "apprunner/ListVpcConnectors/DescribeVpcConnector";
/// Synthetic pair for model-only refusals that end before any SDK dispatch.
const SYNTHETIC_PAIR: &str = "bindings/ListParents0/ListChildren";

fn response(request: &str) -> TestResult<(u16, &'static str)> {
    match server::target(request)? {
        "ListUserPools" => Ok((200, r#"{"UserPools":[{"Id":"one"},{"Id":"two"}]}"#)),
        "ListUserPoolClients" => Ok((
            200,
            r#"{"UserPoolClients":[{"ClientId":"child","UserPoolId":"one"}]}"#,
        )),
        _ => Err("unexpected probe operation".into()),
    }
}

async fn compare(list: &str, describe: &str) -> TestResult<(String, String)> {
    let bytes = catalog::apprunner_compare_catalog()?;
    let (report, overlay, requests) = compare_catalog(&bytes, &[list, describe]).await?;
    let request = requests.get(1).ok_or("describe request missing")?;
    assert!(request.contains("\"VpcConnectorArn\":\"one\""));
    Ok((report, overlay))
}

async fn compare_catalog(
    bytes: &[u8],
    bodies: &[&str],
) -> TestResult<(String, String, Vec<String>)> {
    compare_catalog_pair(bytes, PAIR, bodies).await
}

async fn compare_catalog_pair(
    bytes: &[u8],
    pair: &str,
    bodies: &[&str],
) -> TestResult<(String, String, Vec<String>)> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let server = Server::new().await?;
    let test_context = Context::new(&server)?;
    let sdk_context = test_context.sdk_context().await?;
    let account = AccountId::parse("123456789012")?;
    let probe = Probe {
        catalog: &catalog,
        context: &sdk_context,
        executor: test_context.executor(),
        region: test_context.region(),
        endpoint: test_context.endpoint(),
        services: &[],
    };
    let (completed, completion) = tokio::sync::oneshot::channel();
    let ((report, evidence), requests) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(
            async {
                let result = probe.compare_pair(pair, &account).await;
                completed.send(()).map_err(|_| "comparison server closed")?;
                Ok::<_, Box<dyn std::error::Error>>(result?)
            },
            server.serve_until(bodies, completion)
        )
    })
    .await??;
    Ok((
        report,
        overlays(evidence.into_iter().collect(), "2026-11-24T00:00:00Z")?,
        requests,
    ))
}

pub(super) fn extra_member_catalog() -> TestResult<Vec<u8>> {
    fixture::compiled_with_model(
        1,
        |_| {},
        |_| {},
        |shapes| {
            shapes.insert(
                "n#ParentItem".into(),
                serde_json::json!({
                    "type":"structure","members":{"Id":{"target":"smithy.api#String"}}
                }),
            );
            shapes.insert(
                "n#ParentItems".into(),
                serde_json::json!({
                    "type":"list","member":{"target":"n#ParentItem"}
                }),
            );
            shapes.insert("n#ParentOutput".into(), serde_json::json!({
            "type":"structure","members":{"Items":{"target":"n#ParentItems"},"NextToken":{"target":"smithy.api#String"}}
        }));
            shapes.insert("n#ListParents0".into(), serde_json::json!({
            "type":"operation","input":{"target":"n#Input"},"output":{"target":"n#ParentOutput"}
        }));
        },
    )
}

#[tokio::test]
async fn given_equal_raw_items_when_probed_then_overlay_contains_resource_evidence() -> TestResult {
    let list = r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7}]}"#;
    let describe = r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#;
    let (report, overlay) = compare(list, describe).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tequal\t1\n"
    );
    assert!(overlay.contains("skip = [\"DescribeVpcConnector\"]"));
    assert!(overlay.contains("resources = 1"));
    assert!(overlay.contains(
        "[service.\"apprunner\".operation.ListVpcConnectors.skip_evidence.DescribeVpcConnector]"
    ));
    Ok(())
}

#[tokio::test]
async fn given_raw_null_when_describe_fills_it_then_probe_names_member_and_prints_no_skip()
-> TestResult {
    let (report, overlay) = compare(
        r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":null}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#,
    )
    .await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tdifferent\t$.VpcConnectorRevision\n"
    );
    assert_eq!(overlay, "");
    Ok(())
}

#[tokio::test]
async fn given_extra_describe_value_when_probed_then_missing_member_prevents_skip() -> TestResult {
    let (report, overlay) = compare(
        r#"{"VpcConnectors":[{"VpcConnectorArn":"one"}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#,
    )
    .await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tdifferent\t$.VpcConnectorRevision\n"
    );
    assert_eq!(overlay, "");
    Ok(())
}

/// The generated converters for both operations track no wire presence, so the SDK decodes
/// JSON `null` and an absent member to the same `None`; the stored list and describe records
/// are then identical, and only a filled value on one side may refuse the skip.
#[tokio::test]
async fn given_missing_null_and_value_on_either_side_when_compared_then_only_values_refuse_skip()
-> TestResult {
    let absent_list = r#"{"VpcConnectors":[{"VpcConnectorArn":"one"}]}"#;
    let null_list = r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":null}]}"#;
    let filled_list = r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7}]}"#;
    let absent_describe = r#"{"VpcConnector":{"VpcConnectorArn":"one"}}"#;
    let null_describe = r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":null}}"#;
    let different =
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tdifferent\t$.VpcConnectorRevision\n";
    let equal = "apprunner/ListVpcConnectors/DescribeVpcConnector\tequal\t1\n";
    for (case, list, describe, expected) in [
        (
            "absent list, null describe",
            absent_list,
            null_describe,
            equal,
        ),
        (
            "null list, absent describe",
            null_list,
            absent_describe,
            equal,
        ),
        (
            "filled list, absent describe",
            filled_list,
            absent_describe,
            different,
        ),
        (
            "filled list, null describe",
            filled_list,
            null_describe,
            different,
        ),
    ] {
        let (report, overlay) = compare(list, describe).await?;
        assert_eq!(report, expected, "case: {case}");
        assert_eq!(overlay.is_empty(), expected == different, "case: {case}");
    }
    Ok(())
}

#[tokio::test]
async fn given_difference_on_second_list_page_when_compared_then_all_pages_prevent_skip()
-> TestResult {
    let bytes = catalog::apprunner_compare_catalog()?;
    let bodies = [
        r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7}],"NextToken":"second"}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#,
        r#"{"VpcConnectors":[{"VpcConnectorArn":"two","VpcConnectorRevision":null}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"two","VpcConnectorRevision":8}}"#,
    ];
    let (report, overlay, requests) = compare_catalog(&bytes, &bodies).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tdifferent\t$.VpcConnectorRevision\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 4);
    assert!(
        requests
            .get(2)
            .ok_or("second page request missing")?
            .contains("\"NextToken\":\"second\"")
    );
    assert!(
        requests
            .get(3)
            .ok_or("second describe request missing")?
            .contains("\"VpcConnectorArn\":\"two\"")
    );
    Ok(())
}

#[tokio::test]
async fn given_no_seeded_resources_when_compared_then_pair_is_unverified_without_overlay()
-> TestResult {
    let bytes = catalog::apprunner_compare_catalog()?;
    let (report, overlay, requests) = compare_catalog(&bytes, &[r#"{"VpcConnectors":[]}"#]).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tunverified\tno seeded resources\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 1);
    Ok(())
}

/// App Runner list/describe pair plus `ListServices`, a second producer whose ARN can feed
/// `DescribeVpcConnector` without coming from the compared parent.
fn apprunner_foreign_catalog(
    mut customize: impl FnMut(&mut catalog_tool::overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<Vec<u8>> {
    catalog::compile_services(
        &[
            ("sts", "sts", "2011-06-15", &["GetCallerIdentity"]),
            (
                "apprunner",
                "apprunner",
                "2020-05-15",
                &["ListVpcConnectors", "DescribeVpcConnector", "ListServices"],
            ),
        ],
        |_, operation, plan| {
            if operation == "DescribeVpcConnector" {
                customize(plan)?;
            }
            Ok(())
        },
    )
}

fn foreign_binding() -> TestResult<catalog_tool::overlay::Binding> {
    use catalog_tool::overlay::{Binding, MemberPath, OperationName};
    Ok(Binding::From {
        operation: OperationName::new("ListServices")?,
        path: MemberPath::new("ServiceArn")?,
    })
}

#[tokio::test]
async fn given_one_seeded_and_one_empty_bound_branch_when_compared_then_count_is_unverified()
-> TestResult {
    use catalog_tool::overlay::{Binding, ExecutionBranch, MemberPath, OperationName, Scope};
    let arn = MemberPath::new("VpcConnectorArn")?;
    let local = Binding::From {
        operation: OperationName::new("ListVpcConnectors")?,
        path: MemberPath::new("VpcConnectorArn")?,
    };
    let bytes = apprunner_foreign_catalog(|plan| {
        plan.branches = ["seeded", "empty"]
            .map(|discriminator| ExecutionBranch {
                discriminator: discriminator.into(),
                fixed: BTreeMap::new(),
                bind: BTreeMap::from([(arn.clone(), local.clone())]),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            })
            .to_vec();
        Ok(())
    })?;
    let row = r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7}]}"#;
    let describe = r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#;
    let (report, overlay, requests) =
        compare_catalog(&bytes, &[row, describe, r#"{"VpcConnectors":[]}"#]).await?;
    assert_eq!(requests.len(), 3);
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tunverified\tcompared 1 before an empty branch variant\n"
    );
    assert!(overlay.is_empty());
    Ok(())
}

#[tokio::test]
async fn given_unbound_child_when_compared_then_pair_is_unverified_without_requests() -> TestResult
{
    use catalog_tool::overlay::MemberPath;
    let bytes = apprunner_foreign_catalog(|plan| {
        plan.bind.clear();
        plan.bind
            .insert(MemberPath::new("VpcConnectorArn")?, foreign_binding()?);
        Ok(())
    })?;
    let (report, overlay, requests) = compare_catalog(&bytes, &[]).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tunverified\tchild binding is not exclusive to the parent branch\n"
    );
    assert_eq!(overlay, "");
    assert!(requests.is_empty());
    Ok(())
}

#[tokio::test]
async fn given_difference_only_in_second_row_when_compared_then_every_resource_prevents_skip()
-> TestResult {
    let bytes = catalog::apprunner_compare_catalog()?;
    let bodies = [
        r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7},{"VpcConnectorArn":"two","VpcConnectorRevision":8}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"two","VpcConnectorRevision":9}}"#,
    ];
    let (report, overlay, requests) = compare_catalog(&bytes, &bodies).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tdifferent\t$.VpcConnectorRevision\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 3);
    assert!(
        requests
            .get(2)
            .ok_or("second describe request missing")?
            .contains("\"VpcConnectorArn\":\"two\"")
    );
    Ok(())
}

#[tokio::test]
async fn given_extra_describe_model_member_omitted_on_both_sides_when_compared_then_skip_is_refused()
-> TestResult {
    let bytes = extra_member_catalog()?;
    let body = r#"{"Items":[{"Id":"one"}]}"#;
    let (report, overlay, requests) =
        compare_catalog_pair(&bytes, SYNTHETIC_PAIR, &[body, body]).await?;
    assert_eq!(
        report,
        "bindings/ListParents0/ListChildren\tdifferent\t$.Count\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 0);
    Ok(())
}

#[tokio::test]
async fn given_mismatched_list_and_describe_shapes_when_compared_then_refused_without_requests()
-> TestResult {
    let bytes = extra_member_catalog()?;
    let pair = "bindings/ListParents0/ListChildren";
    let (report, overlay, requests) = compare_catalog_pair(&bytes, pair, &[]).await?;
    assert_eq!(report, format!("{pair}\tdifferent\t$.Count\n"));
    assert_eq!(overlay, "");
    assert!(requests.is_empty());
    Ok(())
}

#[tokio::test]
async fn given_child_with_two_producers_when_compared_then_no_skip_receipt_is_emitted() -> TestResult
{
    let bytes = mixed_producer_catalog()?;
    let (report, overlay, requests) = compare_catalog_pair(&bytes, SYNTHETIC_PAIR, &[]).await?;
    assert_eq!(
        report,
        "bindings/ListParents0/ListChildren\tunverified\tchild binding is not exclusive to the parent branch\n"
    );
    assert!(overlay.is_empty());
    assert!(requests.is_empty());
    Ok(())
}

#[tokio::test]
async fn given_seeded_then_foreign_bound_child_branch_when_compared_then_count_is_unverified()
-> TestResult {
    use catalog_tool::overlay::{Binding, ExecutionBranch, MemberPath, OperationName, Scope};
    let arn = MemberPath::new("VpcConnectorArn")?;
    let local = Binding::From {
        operation: OperationName::new("ListVpcConnectors")?,
        path: MemberPath::new("VpcConnectorArn")?,
    };
    let bytes = apprunner_foreign_catalog(|plan| {
        plan.bind.clear();
        plan.bind.insert(arn.clone(), foreign_binding()?);
        plan.branches = vec![
            ExecutionBranch {
                discriminator: "bound".into(),
                fixed: BTreeMap::new(),
                bind: BTreeMap::from([(arn.clone(), local.clone())]),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            },
            ExecutionBranch {
                discriminator: "foreign".into(),
                fixed: BTreeMap::new(),
                bind: BTreeMap::new(),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            },
        ];
        Ok(())
    })?;
    let row = r#"{"VpcConnectors":[{"VpcConnectorArn":"one","VpcConnectorRevision":7}]}"#;
    let describe = r#"{"VpcConnector":{"VpcConnectorArn":"one","VpcConnectorRevision":7}}"#;
    let (report, overlay, requests) = compare_catalog(&bytes, &[row, describe]).await?;
    assert_eq!(
        report,
        "apprunner/ListVpcConnectors/DescribeVpcConnector\tunverified\tcompared 1 before a child branch not bound exclusively to the parent\n"
    );
    assert!(overlay.is_empty());
    assert_eq!(requests.len(), 2);
    Ok(())
}

fn mixed_producer_catalog() -> TestResult<Vec<u8>> {
    use catalog_tool::overlay::{Binding, MemberPath, OperationName};
    let binding = |operation| -> TestResult<Binding> {
        Ok(Binding::From {
            operation: OperationName::new(operation)?,
            path: MemberPath::new("Id")?,
        })
    };
    let local = binding("ListParents0")?;
    let foreign = binding("ListParents1")?;
    let entity = MemberPath::new("EntityId")?;
    let organization = MemberPath::new("OrganizationId")?;
    fixture::compiled(2, |child| {
        child.bind.insert(entity, local);
        child.bind.insert(organization, foreign);
    })
}

async fn compare_command(
    when: &str,
    pairs: &[String],
) -> TestResult<Result<(String, String), ProbeError>> {
    let bytes = catalog::compile_services(
        &[(
            "apprunner",
            "apprunner",
            "2020-05-15",
            &["ListVpcConnectors", "DescribeVpcConnector"],
        )],
        |_, _, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    inventory_sweep::validate_sdk_catalog(&catalog)?;
    let server = Server::new().await?;
    let test_context = Context::new(&server)?;
    let sdk_context = test_context.sdk_context().await?;
    let probe = Probe {
        catalog: &catalog,
        context: &sdk_context,
        executor: test_context.executor(),
        region: test_context.region(),
        endpoint: test_context.endpoint(),
        services: &[],
    };
    let (completed, completion) = tokio::sync::oneshot::channel();
    let (result, requests) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(
            async {
                let result = probe.compare(pairs, when).await;
                completed.send(()).map_err(|_| "comparison server closed")?;
                Ok::<_, Box<dyn std::error::Error>>(result)
            },
            server.serve_until(&[], completion)
        )
    })
    .await??;
    assert_eq!(requests.len(), 0);
    Ok(result)
}

#[tokio::test]
async fn given_empty_comparison_date_when_command_runs_then_date_is_refused() -> TestResult {
    assert!(matches!(
        compare_command("", &[PAIR.into()]).await?,
        Err(ProbeError::Invalid(
            "comparison date must be bounded nonempty text"
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn given_no_account_identity_when_command_runs_then_comparison_is_refused() -> TestResult {
    assert!(matches!(
        compare_command("2026-11-24", &[PAIR.into()]).await?,
        Err(ProbeError::Invalid(
            "comparison requires successful account identity probe"
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn given_duplicate_pair_when_compare_runs_then_rejected_before_any_request() -> TestResult {
    assert!(matches!(
        compare_command("2026-11-24", &[PAIR.into(), PAIR.into()]).await?,
        Err(ProbeError::DuplicatePair(_))
    ));
    Ok(())
}

#[test]
fn given_unicode_and_quotes_in_receipt_when_rendered_then_toml_round_trips() -> TestResult {
    let compared = "members\u{2028}\"equal\"\\checked";
    let when = "2026-11-24\u{2028}reviewed";
    let overlay = overlays(
        vec![Evidence {
            service: "bindings".into(),
            parent: "ListParents0".into(),
            child: "ListChildren".into(),
            inputs_sha256: "a".repeat(64),
            compared: compared.into(),
            resources: 3,
        }],
        when,
    )?;
    let parsed: toml::Value = toml::from_str(&overlay)?;
    let parent = parsed
        .get("service")
        .and_then(|value| value.get("bindings"))
        .and_then(|value| value.get("operation"))
        .and_then(|value| value.get("ListParents0"))
        .ok_or("parent missing")?;
    assert_eq!(
        parent.get("skip").and_then(toml::Value::as_array),
        Some(&vec![toml::Value::String("ListChildren".into())])
    );
    let evidence = parent
        .get("skip_evidence")
        .and_then(|value| value.get("ListChildren"))
        .ok_or("receipt missing")?;
    assert_eq!(
        evidence.get("compared").and_then(toml::Value::as_str),
        Some(compared)
    );
    assert_eq!(
        evidence.get("when").and_then(toml::Value::as_str),
        Some(when)
    );
    assert_eq!(
        evidence.get("resources").and_then(toml::Value::as_integer),
        Some(3)
    );
    Ok(())
}

#[test]
fn given_two_services_with_same_parent_when_rendered_then_both_receipts_parse() -> TestResult {
    let evidence = [("first-service", 2), ("second-service", 3)]
        .into_iter()
        .map(|(service, resources)| Evidence {
            service: service.into(),
            parent: "ListThings".into(),
            child: "DescribeThing".into(),
            inputs_sha256: "a".repeat(64),
            compared: "equal seeded values".into(),
            resources,
        })
        .collect();
    let receipt: toml::Value = toml::from_str(&overlays(evidence, "2026-11-24")?)?;
    for (service, resources) in [("first-service", 2), ("second-service", 3)] {
        let stored_count = receipt
            .get("service")
            .and_then(|value| value.get(service))
            .and_then(|value| value.get("operation"))
            .and_then(|value| value.get("ListThings"))
            .and_then(|value| value.get("skip_evidence"))
            .and_then(|value| value.get("DescribeThing"))
            .and_then(|value| value.get("resources"))
            .and_then(toml::Value::as_integer);
        assert_eq!(stored_count, Some(resources));
    }
    Ok(())
}

#[tokio::test]
async fn given_newline_comparison_date_when_command_runs_then_exact_date_error_is_returned()
-> TestResult {
    assert!(matches!(
        compare_command("2026-11-24\nreviewed", &[PAIR.into()]).await?,
        Err(ProbeError::Invalid(
            "comparison date must be bounded nonempty text"
        ))
    ));
    Ok(())
}

fn nested_member_catalog(container: &str) -> TestResult<Vec<u8>> {
    fixture::compiled_with_model(
        1,
        |_| {},
        |_| {},
        |shapes| {
            shapes.insert(
                "n#ParentNestedItem".into(),
                serde_json::json!({
                    "type":"structure","members":{"Id":{"target":"smithy.api#String"}}
                }),
            );
            shapes.insert("n#ChildNestedItem".into(), serde_json::json!({
            "type":"structure","members":{"Id":{"target":"smithy.api#String"},"Count":{"target":"smithy.api#Long"}}
        }));
            for prefix in ["Parent", "Child"] {
                let target = format!("n#{prefix}NestedItem");
                let shape = if container == "list" {
                    serde_json::json!({"type":"list","member":{"target":target}})
                } else {
                    serde_json::json!({"type":"map","key":{"target":"smithy.api#String"},"value":{"target":target}})
                };
                shapes.insert(format!("n#{prefix}Nested"), shape);
            }
            shapes.insert("n#ParentItem".into(), serde_json::json!({
            "type":"structure","members":{"Id":{"target":"smithy.api#String"},"Items":{"target":"n#ParentNested"}}
        }));
            shapes.insert("n#Item".into(), serde_json::json!({
            "type":"structure","members":{"Id":{"target":"smithy.api#String"},"Items":{"target":"n#ChildNested"}}
        }));
            shapes.insert(
                "n#ParentItems".into(),
                serde_json::json!({
                    "type":"list","member":{"target":"n#ParentItem"}
                }),
            );
            shapes.insert("n#ParentOutput".into(), serde_json::json!({
            "type":"structure","members":{"Items":{"target":"n#ParentItems"},"NextToken":{"target":"smithy.api#String"}}
        }));
            shapes.insert("n#ListParents0".into(), serde_json::json!({
            "type":"operation","input":{"target":"n#Input"},"output":{"target":"n#ParentOutput"}
        }));
        },
    )
}

#[tokio::test]
async fn given_extra_describe_list_element_member_when_raw_values_match_then_skip_is_refused()
-> TestResult {
    let bytes = nested_member_catalog("list")?;
    let body = r#"{"Items":[{"Id":"one","Items":[]}]}"#;
    let (report, overlay, requests) =
        compare_catalog_pair(&bytes, SYNTHETIC_PAIR, &[body, body]).await?;
    assert_eq!(
        report,
        "bindings/ListParents0/ListChildren\tdifferent\t$.Items[].Count\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 0);
    Ok(())
}

#[tokio::test]
async fn given_extra_describe_map_value_member_when_raw_values_match_then_skip_is_refused()
-> TestResult {
    let bytes = nested_member_catalog("map")?;
    let body = r#"{"Items":[{"Id":"one","Items":{}}]}"#;
    let (report, overlay, requests) =
        compare_catalog_pair(&bytes, SYNTHETIC_PAIR, &[body, body]).await?;
    assert_eq!(
        report,
        "bindings/ListParents0/ListChildren\tdifferent\t$.Items[].Count\n"
    );
    assert_eq!(overlay, "");
    assert_eq!(requests.len(), 0);
    Ok(())
}

#[tokio::test]
async fn given_root_and_child_tokens_when_probed_then_only_first_pages_are_requested() -> TestResult
{
    let bytes = catalog::cognito_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    inventory_sweep::validate_sdk_catalog(&catalog)?;
    let server = Server::new().await?;
    let test_context = Context::new(&server)?;
    let sdk_context = test_context.sdk_context().await?;
    let probe = async {
        Ok(crate::probe::run(
            &catalog,
            &sdk_context,
            test_context.executor(),
            test_context.region(),
            test_context.endpoint(),
            &[],
        )
        .await?)
    };
    let (report, requests) = server.capture_with(probe, response).await?;
    let targets = requests
        .iter()
        .map(|request| server::target(request))
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(targets, ["ListUserPools", "ListUserPoolClients"]);
    assert!(report.contains("cognito-identity-provider ListUserPools awsJson1_1 items 2"));
    assert!(report.contains("cognito-identity-provider ListUserPoolClients awsJson1_1 items 1"));
    Ok(())
}

#[tokio::test]
async fn given_sdk_context_when_one_shot_list_probe_runs_then_items_and_request_are_exact()
-> TestResult {
    let bytes = catalog::cognito_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    let account = AccountId::parse("123456789012")?;
    let (answer, requests) = server
        .capture_with(
            context.once(
                &catalog,
                "cognito-identity-provider",
                "ListUserPools",
                Some(&account),
            ),
            response,
        )
        .await?;
    let answer = answer?;
    let request = requests.first().ok_or("list request missing")?;
    assert_eq!(answer.items, 2);
    assert_eq!(server::target(request)?, "ListUserPools");
    assert_eq!(requests.len(), 1);
    Ok(())
}
