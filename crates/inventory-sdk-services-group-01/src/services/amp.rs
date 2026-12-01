use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "amp/op_describe_workspace.rs"]
mod op_describe_workspace;
#[path = "amp/op_list_anomaly_detectors.rs"]
mod op_list_anomaly_detectors;
#[path = "amp/op_list_rule_groups_namespaces.rs"]
mod op_list_rule_groups_namespaces;
#[path = "amp/op_list_scrapers.rs"]
mod op_list_scrapers;
#[path = "amp/op_list_workspaces.rs"]
mod op_list_workspaces;

fn client(context: &Context) -> Result<aws_sdk_amp::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_amp::Client>("aws_sdk_amp", context.max_body_bytes(), || {
        let config = aws_sdk_amp::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_amp::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeWorkspace" | "describe_workspace" => true,
        "ListAnomalyDetectors" | "list_anomaly_detectors" => true,
        "ListRuleGroupsNamespaces" | "list_rule_groups_namespaces" => true,
        "ListScrapers" | "list_scrapers" => true,
        "ListWorkspaces" | "list_workspaces" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeWorkspace" | "describe_workspace" => op_describe_workspace::invoke(context, input).await,
        "ListAnomalyDetectors" | "list_anomaly_detectors" => op_list_anomaly_detectors::invoke(context, input).await,
        "ListRuleGroupsNamespaces" | "list_rule_groups_namespaces" => op_list_rule_groups_namespaces::invoke(context, input).await,
        "ListScrapers" | "list_scrapers" => op_list_scrapers::invoke(context, input).await,
        "ListWorkspaces" | "list_workspaces" => op_list_workspaces::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amp"))),
    }
}
