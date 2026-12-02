use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeCustomPlugin" | "describe_custom_plugin" | "ListConnectorOperations" | "list_connector_operations" | "ListConnectors" | "list_connectors" | "ListCustomPlugins" | "list_custom_plugins" | "ListWorkerConfigurations" | "list_worker_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCustomPlugin" | "describe_custom_plugin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_custom_plugin::invoke(context, input)); future.await }
        "ListConnectorOperations" | "list_connector_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connector_operations::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListCustomPlugins" | "list_custom_plugins" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_plugins::invoke(context, input)); future.await }
        "ListWorkerConfigurations" | "list_worker_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_worker_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafkaconnect"))),
    }
}
