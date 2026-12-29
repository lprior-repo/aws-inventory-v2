#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate encode errors with `?`"
)]

use inventory_core::catalog::Catalog;
use inventory_core::record::Value;

use super::{RestParts, encode};
use crate::Services;
use crate::ir::{MemberIr, OperationIr, ServiceIr, UriSegment};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

static CATALOG: std::sync::LazyLock<Result<Vec<u8>, String>> = std::sync::LazyLock::new(|| {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    std::fs::read(path).map_err(|error| error.to_string())
});

fn services() -> TestResult<Services<'static>> {
    let bytes = CATALOG.as_ref().map_err(String::as_str)?;
    Ok(Services::new(Catalog::open(bytes)?)?)
}

fn encoded(
    service: &ServiceIr,
    operation: &OperationIr,
    greedy_label: &str,
) -> TestResult<RestParts> {
    let input = service.shape(operation.input)?;
    let values = operation
        .uri
        .segments
        .iter()
        .filter_map(|segment| match segment {
            UriSegment::Label { member, greedy } => input.member(*member).map(|member| {
                (
                    member,
                    Value::Text(if *greedy { greedy_label } else { "parity" }.into()),
                )
            }),
            UriSegment::Literal(_) => None,
        })
        .collect::<Vec<_>>();
    let members = values
        .iter()
        .map(|(member, value)| (*member, value))
        .collect::<Vec<(&MemberIr, &Value)>>();
    Ok(encode(service, operation, &members)?)
}

#[test]
fn modeled_query_names_preserve_whitespace_without_creating_invalid_uris() -> TestResult<()> {
    let services = services()?;
    let service = services.get("transcribe")?;
    let operation = service
        .operation("ListLanguageModels")
        .ok_or("missing operation")?;
    let input = service.shape(operation.input)?;
    let (_, member) = input
        .member_by_name("StatusEquals")
        .ok_or("missing status filter")?;
    let status = Value::Text("COMPLETED".into());
    let parts = encode(service, operation, &[(member, &status)])?;
    let uri = parts.target.parse::<http::Uri>()?;
    assert_eq!(
        uri.query(),
        Some("%20%20%20%20%20%20%20%20%20StatusEquals=COMPLETED")
    );
    Ok(())
}

#[test]
fn sdk_paths_omit_redundant_trailing_slashes() -> TestResult<()> {
    let services = services()?;
    for (service_name, operation_name, expected) in [
        ("bedrock-agent", "ListAgents", "/agents/"),
        (
            "bedrock-agentcore-control",
            "ListAgentRuntimes",
            "/runtimes",
        ),
        (
            "bedrock-agentcore-control",
            "ListAgentRuntimeEndpoints",
            "/runtimes/parity/runtime-endpoints",
        ),
        ("bedrock-agentcore-control", "ListGateways", "/gateways"),
        (
            "bedrock-agentcore-control",
            "ListGatewayTargets",
            "/gateways/parity/targets",
        ),
        ("bedrock-agentcore-control", "ListMemories", "/memories"),
        ("bedrock-data-automation", "ListBlueprints", "/blueprints"),
        (
            "bedrock-data-automation",
            "ListDataAutomationLibraries",
            "/data-automation-libraries",
        ),
        (
            "bedrock-data-automation",
            "ListDataAutomationProjects",
            "/data-automation-projects",
        ),
        ("mpa", "ListApprovalTeams", "/approval-teams?List"),
        ("mpa", "ListIdentitySources", "/identity-sources?List"),
    ] {
        let service = services.get(service_name)?;
        let operation = service
            .operation(operation_name)
            .ok_or("operation missing")?;
        let target = encoded(service, operation, "parity")?.target;
        if target != expected {
            return Err(format!("{service_name}.{operation_name}: {target} != {expected}").into());
        }
    }
    Ok(())
}

#[test]
fn trailing_slashes_in_greedy_labels_remain_meaningful() -> TestResult<()> {
    let services = services()?;
    let service = services.get("s3")?;
    let operation = service.operation("GetObject").ok_or("GetObject missing")?;
    let parts = encoded(service, operation, "folder/")?;
    if parts.target != "/folder/?x-id=GetObject" {
        return Err(format!("greedy label slash was changed: {}", parts.target).into());
    }
    if parts.bucket.as_deref() != Some("parity") {
        return Err("bucket label was not preserved".into());
    }
    Ok(())
}
