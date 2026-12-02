use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "application_discovery_service/op_describe_agents.rs"]
mod op_describe_agents;
#[path = "application_discovery_service/op_describe_continuous_exports.rs"]
mod op_describe_continuous_exports;
#[path = "application_discovery_service/op_describe_export_configurations.rs"]
mod op_describe_export_configurations;
#[path = "application_discovery_service/op_describe_export_tasks.rs"]
mod op_describe_export_tasks;
#[path = "application_discovery_service/op_describe_import_tasks.rs"]
mod op_describe_import_tasks;

fn client(context: &Context) -> Result<aws_sdk_applicationdiscovery::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_applicationdiscovery::Client>("aws_sdk_applicationdiscovery", context.max_body_bytes(), || {
        let config = aws_sdk_applicationdiscovery::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_applicationdiscovery::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAgents" | "describe_agents" | "DescribeContinuousExports" | "describe_continuous_exports" | "DescribeExportConfigurations" | "describe_export_configurations" | "DescribeExportTasks" | "describe_export_tasks" | "DescribeImportTasks" | "describe_import_tasks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAgents" | "describe_agents" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_agents::invoke(context, input)); future.await }
        "DescribeContinuousExports" | "describe_continuous_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_continuous_exports::invoke(context, input)); future.await }
        "DescribeExportConfigurations" | "describe_export_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_configurations::invoke(context, input)); future.await }
        "DescribeExportTasks" | "describe_export_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_tasks::invoke(context, input)); future.await }
        "DescribeImportTasks" | "describe_import_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_import_tasks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-discovery-service"))),
    }
}
