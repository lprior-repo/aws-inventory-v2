use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAgents" | "describe_agents" => true,
        "DescribeContinuousExports" | "describe_continuous_exports" => true,
        "DescribeExportConfigurations" | "describe_export_configurations" => true,
        "DescribeExportTasks" | "describe_export_tasks" => true,
        "DescribeImportTasks" | "describe_import_tasks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAgents" | "describe_agents" => op_describe_agents::invoke(context, input).await,
        "DescribeContinuousExports" | "describe_continuous_exports" => op_describe_continuous_exports::invoke(context, input).await,
        "DescribeExportConfigurations" | "describe_export_configurations" => op_describe_export_configurations::invoke(context, input).await,
        "DescribeExportTasks" | "describe_export_tasks" => op_describe_export_tasks::invoke(context, input).await,
        "DescribeImportTasks" | "describe_import_tasks" => op_describe_import_tasks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-discovery-service"))),
    }
}
