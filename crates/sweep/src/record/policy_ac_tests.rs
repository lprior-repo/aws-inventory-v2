mod archive_rules;
mod children_ab;
use crate::consumer_fixture as fixture;
mod gateway_audit_batch;
mod membership;
mod tags_and_policies;
mod views;
use crate::execution::page::cursor;
use crate::execution::routing;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, invoke, value_from_record};

use super::*;
use fixture::{TestResult, compile};
use inventory_core::catalog::runtime::{CallablePlan, RuntimeCatalog, RuntimeProtocol};
use serde_json::{Value as Json, json};

fn resource_key(
    account: &inventory_core::inventory::AccountId,
    region: &inventory_core::inventory::Region,
    kind: &str,
    id: &str,
) -> TestResult<inventory_core::inventory::ResourceKey> {
    Ok(inventory_core::inventory::ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: inventory_core::inventory::Kind::parse(kind)?,
        id: inventory_core::inventory::ResourceId::parse(id)?,
    })
}

fn replay_response(plan: &CallablePlan<'_>, body: &Json) -> TestResult<ReplayResponse> {
    let payload = match plan.protocol() {
        RuntimeProtocol::RpcV2Cbor => crate::test_cbor::json_to_cbor(body)?,
        _ => serde_json::to_vec(body)?,
    };
    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RpcV2Cbor => "application/cbor",
        RuntimeProtocol::RestJson1 => "application/json",
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => {
            return Err("root replay requires JSON or CBOR response".into());
        }
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    Ok(ReplayResponse::new(http::StatusCode::OK, headers, payload))
}
struct SdkPage {
    request: crate::sdk_test_support::CapturedRequest,
    record: Record,
}

impl std::ops::Deref for SdkPage {
    type Target = crate::sdk_test_support::CapturedRequest;

    fn deref(&self) -> &Self::Target {
        &self.request
    }
}

async fn sdk_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    input: &Record,
    body: &Json,
) -> TestResult<SdkPage> {
    let mut replay = SdkReplay::new([replay_response(plan, body)?]).await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let page = invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(input)?,
    )
    .await?;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or("SDK request absent")?;
    Ok(SdkPage {
        request,
        record: page.record,
    })
}

fn fixture_record(body: &Json) -> TestResult<Record> {
    let fields = crate::sdk_test_support::production_fields()?;
    crate::sdk_test_support::record_from_json(&fields, body)
}

fn only_id(record: &Record, plan: &CallablePlan<'_>) -> TestResult<ResourceId> {
    let rows = item_records(record, plan.items())?;
    assert_eq!(
        rows.len(),
        1,
        "{}.{}",
        plan.service_name(),
        plan.operation_name()
    );
    Ok(resource_id(
        rows.first().ok_or("selected row missing")?,
        plan.identity(),
        None,
    )?)
}

type RootCase = (&'static str, &'static str, &'static str, &'static str);

#[test]
fn given_eight_real_paged_roots_when_resumed_then_sdk_requests_and_terminal_pages_are_consumed()
-> TestResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(paged_roots())
}

async fn paged_roots() -> TestResult {
    let groups: &[(&str, &str, &[RootCase])] = &[
        (
            "accessanalyzer",
            "2019-11-01",
            &[("ListAnalyzers", "analyzers", "arn", "nextToken")],
        ),
        (
            "backupsearch",
            "2018-05-10",
            &[("ListSearchJobs", "SearchJobs", "SearchJobArn", "NextToken")],
        ),
        (
            "backup-gateway",
            "2021-01-01",
            &[
                ("ListGateways", "Gateways", "GatewayArn", "NextToken"),
                (
                    "ListHypervisors",
                    "Hypervisors",
                    "HypervisorArn",
                    "NextToken",
                ),
                (
                    "ListVirtualMachines",
                    "VirtualMachines",
                    "ResourceArn",
                    "NextToken",
                ),
            ],
        ),
        (
            "cleanrooms",
            "2022-02-17",
            &[
                (
                    "ListCollaborations",
                    "collaborationList",
                    "arn",
                    "nextToken",
                ),
                (
                    "ListConfiguredTables",
                    "configuredTableSummaries",
                    "arn",
                    "nextToken",
                ),
                ("ListMemberships", "membershipSummaries", "arn", "nextToken"),
            ],
        ),
    ];
    for (service, date, cases) in groups {
        let operations = cases
            .iter()
            .map(|(operation, _, _, _)| *operation)
            .collect::<Vec<_>>();
        let compiled = compile(service, date, &operations)?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        for (operation, items, identity, token) in *cases {
            let plan = catalog
                .lookup(service, operation)
                .ok_or("paged plan missing")?;
            consume_root_case(&catalog, items, identity, token, plan, &compiled.fields).await?;
        }
    }
    Ok(())
}

async fn consume_root_case(
    catalog: &RuntimeCatalog<'_>,
    items: &str,
    identity: &str,
    token: &str,
    plan: &CallablePlan<'_>,
    fields: &catalog_tool::smithy::Registry,
) -> TestResult {
    let service = plan.service_name();
    let operation = plan.operation_name();
    let first_id = "arn:aws:fixture:us-east-1:123456789012:resource/first";
    let last_id = "arn:aws:fixture:us-east-1:123456789012:resource/last";
    let first_item = root_item(service, operation, identity, first_id, "first");
    let first_body = json!({(*items):[first_item],(*token):"resume-token"});
    let last_item = root_item(service, operation, identity, last_id, "last");
    let last_body = json!({(*items):[last_item]});
    let invalid_body = json!({(*items):[],(*token):42});
    let responses = [
        replay_response(plan, &first_body)?,
        replay_response(plan, &last_body)?,
        replay_response(plan, &invalid_body)?,
    ];
    let mut replay = SdkReplay::new(responses).await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let base = crate::input::root_bindings(plan, None, None)?;
    let first_page = invoke(
        catalog,
        &context,
        service,
        operation,
        value_from_record(&base)?,
    )
    .await
    .map_err(|error| std::io::Error::other(format!("{service}.{operation} first page: {error}")))?;
    assert_eq!(
        only_id(&first_page.record, plan)?.as_str(),
        first_id,
        "{service}.{operation}"
    );
    let advance = cursor::Cursor::default()
        .next(
            plan.pagination(),
            &first_page.record,
            &http::HeaderMap::new(),
            10,
        )?
        .ok_or("first page was incorrectly declared terminal")?;
    let restored = cursor::Cursor::decode(Some(advance.cursor.as_bytes()))?;
    assert_eq!(restored.pages, 1);
    assert!(!restored.partial);
    let cursor_fields = restored.request_fields(plan.pagination())?;
    assert_eq!(cursor_fields.len(), 1, "{service}.{operation}");
    let cursor_field = cursor_fields
        .first()
        .ok_or("resumed cursor field missing")?;
    assert_eq!(
        cursor_field.path.as_ref(),
        &[fields.id(token).ok_or("cursor field absent")?]
    );
    assert!(
        matches!(&cursor_field.value, inventory_core::record::Value::Text(value) if value == "resume-token")
    );
    let resumed_input = crate::input::merge_input(&base, &cursor_fields)?;
    let last_page = invoke(
        catalog,
        &context,
        service,
        operation,
        value_from_record(&resumed_input)?,
    )
    .await
    .map_err(|error| {
        std::io::Error::other(format!("{service}.{operation} resumed page: {error}"))
    })?;
    assert_eq!(
        only_id(&last_page.record, plan)?.as_str(),
        last_id,
        "{service}.{operation}"
    );
    assert!(
        restored
            .next(
                plan.pagination(),
                &last_page.record,
                &http::HeaderMap::new(),
                10
            )?
            .is_none()
    );
    assert!(
        invoke(
            catalog,
            &context,
            service,
            operation,
            value_from_record(&resumed_input)?
        )
        .await
        .is_err()
    );
    let captured = replay.finish().await?;
    assert_eq!(captured.len(), 3, "{service}.{operation}");
    assert!(
        captured
            .get(1)
            .is_some_and(|request| request_contains(request, b"resume-token"))
    );
    Ok(())
}
fn root_item(service: &str, operation: &str, identity: &str, arn: &str, suffix: &str) -> Json {
    let name = format!("fixture-{suffix}");
    match (service, operation) {
        ("accessanalyzer", _) => {
            json!({"arn":arn,"createdAt":"2025-01-01T00:00:00Z","name":name,"status":"ACTIVE","type":"ACCOUNT"})
        }
        ("cleanrooms", "ListCollaborations") => json!({
            "arn":arn,
            "createTime":"2025-01-01T00:00:00Z",
            "creatorAccountId":"123456789012",
            "creatorDisplayName":"fixture",
            "id":format!("collaboration-{suffix}"),
            "memberStatus":"ACTIVE",
            "name":name,
            "updateTime":"2025-01-01T00:00:00Z"
        }),
        ("cleanrooms", "ListConfiguredTables") => json!({
            "analysisMethod":"DIRECT_QUERY",
            "analysisRuleTypes":[],
            "arn":arn,
            "createTime":"2025-01-01T00:00:00Z",
            "id":format!("configured-table-{suffix}"),
            "name":name,
            "updateTime":"2025-01-01T00:00:00Z"
        }),
        ("cleanrooms", "ListMemberships") => json!({
            "arn":arn,
            "collaborationArn":arn,
            "collaborationCreatorAccountId":"123456789012",
            "collaborationCreatorDisplayName":"fixture",
            "collaborationId":format!("collaboration-{suffix}"),
            "collaborationName":"fixture-collaboration",
            "createTime":"2025-01-01T00:00:00Z",
            "id":format!("membership-{suffix}"),
            "memberAbilities":["CAN_QUERY"],
            "status":"ACTIVE",
            "updateTime":"2025-01-01T00:00:00Z"
        }),
        _ => json!({(*identity):arn}),
    }
}

fn request_contains(request: &crate::sdk_test_support::CapturedRequest, needle: &[u8]) -> bool {
    let uri_contains =
        std::str::from_utf8(needle).is_ok_and(|text| request.uri.to_string().contains(text));
    uri_contains
        || request
            .body
            .windows(needle.len())
            .any(|window| window == needle)
}
