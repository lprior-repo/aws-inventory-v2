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
use fixture::{compile, TestResult};
use inventory_core::catalog::runtime::{CallablePlan, RuntimeCatalog, RuntimeProtocol};
use serde_json::{json, Value as Json};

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
        _ => return Err("root replay requires JSON or CBOR response".into()),
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    Ok(ReplayResponse::new(http::StatusCode::OK, headers, payload))
}
async fn sdk_request(
    plan: &CallablePlan<'_>,
    input: &Record,
    body: &Json,
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    let mut replay = SdkReplay::new([replay_response(plan, body)?]).await?;
    let context = replay
        .context("us-east-1", plan.service_name(), plan.operation_name())
        .await?
        .with_exclusions(plan.excluded_members());
    invoke(
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(input)?,
    )
    .await?;
    replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| "SDK request absent".into())
}

fn decode(_plan: &CallablePlan<'_>, body: &Json) -> TestResult<Record> {
    let fields = crate::sdk_test_support::production_fields()?;
    crate::sdk_test_support::record_from_json(&fields, body)
}


fn only_id(record: &Record, plan: &CallablePlan<'_>) -> TestResult<ResourceId> {
    let rows = item_records(record, plan.items())?;
    assert_eq!(rows.len(), 1);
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
        ("accessanalyzer", "2019-11-01", &[("ListAnalyzers", "analyzers", "arn", "nextToken")]),
        ("backupsearch", "2018-05-10", &[("ListSearchJobs", "SearchJobs", "SearchJobArn", "NextToken")]),
        (
            "backup-gateway",
            "2021-01-01",
            &[
                ("ListGateways", "Gateways", "GatewayArn", "NextToken"),
                ("ListHypervisors", "Hypervisors", "HypervisorArn", "NextToken"),
                ("ListVirtualMachines", "VirtualMachines", "ResourceArn", "NextToken"),
            ],
        ),
        (
            "cleanrooms",
            "2022-02-17",
            &[
                ("ListCollaborations", "collaborationList", "arn", "nextToken"),
                ("ListConfiguredTables", "configuredTableSummaries", "arn", "nextToken"),
                ("ListMemberships", "membershipSummaries", "arn", "nextToken"),
            ],
        ),
    ];
    for (service, date, cases) in groups {
        let operations = cases.iter().map(|(operation, _, _, _)| *operation).collect::<Vec<_>>();
        let compiled = compile(service, date, &operations)?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        for (operation, items, identity, token) in *cases {
            let plan = catalog.lookup(service, operation).ok_or("paged plan missing")?;
            consume_root_case(service, operation, items, identity, token, plan, &compiled.fields).await?;
        }
    }
    Ok(())
}

async fn consume_root_case(
    service: &str,
    operation: &str,
    items: &str,
    identity: &str,
    token: &str,
    plan: &CallablePlan<'_>,
    fields: &catalog_tool::smithy::Registry,
) -> TestResult {
    let first_id = "arn:aws:fixture:us-east-1:123456789012:resource/first";
    let last_id = "arn:aws:fixture:us-east-1:123456789012:resource/last";
    let first_body = json!({(*items):[{(*identity):first_id}],(*token):"resume-token"});
    let last_body = json!({(*items):[{(*identity):last_id}]});
    let invalid_body = json!({(*items):[],(*token):42});
    let responses = [
        replay_response(plan, &first_body)?,
        replay_response(plan, &last_body)?,
        replay_response(plan, &invalid_body)?,
    ];
    let mut replay = SdkReplay::new(responses).await?;
    let context = replay
        .context("us-east-1", service, operation)
        .await?
        .with_exclusions(plan.excluded_members());
    let base = crate::input::root_bindings(plan, None, None)?;
    let first_page = invoke(&context, service, operation, value_from_record(&base)?).await?;
    assert_eq!(only_id(&first_page.record, plan)?.as_str(), first_id, "{service}.{operation}");
    let advance = cursor::Cursor::default()
        .next(plan.pagination(), &first_page.record, &http::HeaderMap::new(), 10)?
        .ok_or("first page was incorrectly declared terminal")?;
    let restored = cursor::Cursor::decode(Some(advance.cursor.as_bytes()))?;
    assert_eq!(restored.pages, 1);
    assert!(!restored.partial);
    let cursor_fields = restored.request_fields(plan.pagination())?;
    assert_eq!(cursor_fields.len(), 1, "{service}.{operation}");
    let cursor_field = cursor_fields.first().ok_or("resumed cursor field missing")?;
    assert_eq!(cursor_field.path.as_ref(), &[fields.id(token).ok_or("cursor field absent")?]);
    assert!(matches!(&cursor_field.value, inventory_core::record::Value::Text(value) if value == "resume-token"));
    let resumed_input = crate::input::merge_input(&base, &cursor_fields)?;
    let last_page = invoke(&context, service, operation, value_from_record(&resumed_input)?).await?;
    assert_eq!(only_id(&last_page.record, plan)?.as_str(), last_id, "{service}.{operation}");
    assert!(restored.next(plan.pagination(), &last_page.record, &http::HeaderMap::new(), 10)?.is_none());
    assert!(invoke(&context, service, operation, value_from_record(&resumed_input)?).await.is_err());
    let captured = replay.finish().await?;
    assert_eq!(captured.len(), 3, "{service}.{operation}");
    assert!(captured.get(1).is_some_and(|request| request_contains(request, b"resume-token")));
    Ok(())
}

fn request_contains(request: &crate::sdk_test_support::CapturedRequest, needle: &[u8]) -> bool {
    let uri_contains = std::str::from_utf8(needle)
        .map_or(false, |text| request.uri.to_string().contains(text));
    uri_contains || request.body.windows(needle.len()).any(|window| window == needle)
}
