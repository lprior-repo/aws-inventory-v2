use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "greengrass/op_list_bulk_deployments.rs"]
mod op_list_bulk_deployments;
#[path = "greengrass/op_list_connector_definition_versions.rs"]
mod op_list_connector_definition_versions;
#[path = "greengrass/op_list_connector_definitions.rs"]
mod op_list_connector_definitions;
#[path = "greengrass/op_list_core_definition_versions.rs"]
mod op_list_core_definition_versions;
#[path = "greengrass/op_list_core_definitions.rs"]
mod op_list_core_definitions;
#[path = "greengrass/op_list_device_definition_versions.rs"]
mod op_list_device_definition_versions;
#[path = "greengrass/op_list_device_definitions.rs"]
mod op_list_device_definitions;
#[path = "greengrass/op_list_function_definition_versions.rs"]
mod op_list_function_definition_versions;
#[path = "greengrass/op_list_function_definitions.rs"]
mod op_list_function_definitions;
#[path = "greengrass/op_list_group_versions.rs"]
mod op_list_group_versions;
#[path = "greengrass/op_list_groups.rs"]
mod op_list_groups;
#[path = "greengrass/op_list_logger_definition_versions.rs"]
mod op_list_logger_definition_versions;
#[path = "greengrass/op_list_logger_definitions.rs"]
mod op_list_logger_definitions;
#[path = "greengrass/op_list_resource_definition_versions.rs"]
mod op_list_resource_definition_versions;
#[path = "greengrass/op_list_resource_definitions.rs"]
mod op_list_resource_definitions;
#[path = "greengrass/op_list_subscription_definition_versions.rs"]
mod op_list_subscription_definition_versions;
#[path = "greengrass/op_list_subscription_definitions.rs"]
mod op_list_subscription_definitions;

fn client(context: &Context) -> Result<aws_sdk_greengrass::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_greengrass::Client>("aws_sdk_greengrass", context.max_body_bytes(), || {
        let config = aws_sdk_greengrass::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_greengrass::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBulkDeployments" | "list_bulk_deployments" | "ListConnectorDefinitionVersions" | "list_connector_definition_versions" | "ListConnectorDefinitions" | "list_connector_definitions" | "ListCoreDefinitionVersions" | "list_core_definition_versions" | "ListCoreDefinitions" | "list_core_definitions" | "ListDeviceDefinitionVersions" | "list_device_definition_versions" | "ListDeviceDefinitions" | "list_device_definitions" | "ListFunctionDefinitionVersions" | "list_function_definition_versions" | "ListFunctionDefinitions" | "list_function_definitions" | "ListGroupVersions" | "list_group_versions" | "ListGroups" | "list_groups" | "ListLoggerDefinitionVersions" | "list_logger_definition_versions" | "ListLoggerDefinitions" | "list_logger_definitions" | "ListResourceDefinitionVersions" | "list_resource_definition_versions" | "ListResourceDefinitions" | "list_resource_definitions" | "ListSubscriptionDefinitionVersions" | "list_subscription_definition_versions" | "ListSubscriptionDefinitions" | "list_subscription_definitions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBulkDeployments" | "list_bulk_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bulk_deployments::invoke(context, input)); future.await }
        "ListConnectorDefinitionVersions" | "list_connector_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connector_definition_versions::invoke(context, input)); future.await }
        "ListConnectorDefinitions" | "list_connector_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connector_definitions::invoke(context, input)); future.await }
        "ListCoreDefinitionVersions" | "list_core_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_core_definition_versions::invoke(context, input)); future.await }
        "ListCoreDefinitions" | "list_core_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_core_definitions::invoke(context, input)); future.await }
        "ListDeviceDefinitionVersions" | "list_device_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_device_definition_versions::invoke(context, input)); future.await }
        "ListDeviceDefinitions" | "list_device_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_device_definitions::invoke(context, input)); future.await }
        "ListFunctionDefinitionVersions" | "list_function_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_function_definition_versions::invoke(context, input)); future.await }
        "ListFunctionDefinitions" | "list_function_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_function_definitions::invoke(context, input)); future.await }
        "ListGroupVersions" | "list_group_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_group_versions::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListLoggerDefinitionVersions" | "list_logger_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_logger_definition_versions::invoke(context, input)); future.await }
        "ListLoggerDefinitions" | "list_logger_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_logger_definitions::invoke(context, input)); future.await }
        "ListResourceDefinitionVersions" | "list_resource_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_definition_versions::invoke(context, input)); future.await }
        "ListResourceDefinitions" | "list_resource_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_definitions::invoke(context, input)); future.await }
        "ListSubscriptionDefinitionVersions" | "list_subscription_definition_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscription_definition_versions::invoke(context, input)); future.await }
        "ListSubscriptionDefinitions" | "list_subscription_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscription_definitions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "greengrass"))),
    }
}
