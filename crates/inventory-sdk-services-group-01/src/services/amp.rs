use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeWorkspace" | "describe_workspace" | "ListAnomalyDetectors" | "list_anomaly_detectors" | "ListRuleGroupsNamespaces" | "list_rule_groups_namespaces" | "ListScrapers" | "list_scrapers" | "ListWorkspaces" | "list_workspaces")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeWorkspace" | "describe_workspace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspace::invoke(context, input)); future.await }
        "ListAnomalyDetectors" | "list_anomaly_detectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_anomaly_detectors::invoke(context, input)); future.await }
        "ListRuleGroupsNamespaces" | "list_rule_groups_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rule_groups_namespaces::invoke(context, input)); future.await }
        "ListScrapers" | "list_scrapers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scrapers::invoke(context, input)); future.await }
        "ListWorkspaces" | "list_workspaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workspaces::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amp"))),
    }
}
