use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "kafkaconnect/op_describe_custom_plugin.rs"]
mod op_describe_custom_plugin;
#[path = "kafkaconnect/op_list_connector_operations.rs"]
mod op_list_connector_operations;
#[path = "kafkaconnect/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "kafkaconnect/op_list_custom_plugins.rs"]
mod op_list_custom_plugins;
#[path = "kafkaconnect/op_list_worker_configurations.rs"]
mod op_list_worker_configurations;

fn client(context: &Context) -> Result<aws_sdk_kafkaconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kafkaconnect::Client>("aws_sdk_kafkaconnect", context.max_body_bytes(), || {
        let config = aws_sdk_kafkaconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kafkaconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeCustomPlugin" | "describe_custom_plugin" => true,
        "ListConnectorOperations" | "list_connector_operations" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListCustomPlugins" | "list_custom_plugins" => true,
        "ListWorkerConfigurations" | "list_worker_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCustomPlugin" | "describe_custom_plugin" => op_describe_custom_plugin::invoke(context, input).await,
        "ListConnectorOperations" | "list_connector_operations" => op_list_connector_operations::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListCustomPlugins" | "list_custom_plugins" => op_list_custom_plugins::invoke(context, input).await,
        "ListWorkerConfigurations" | "list_worker_configurations" => op_list_worker_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafkaconnect"))),
    }
}
