use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListBulkDeployments" | "list_bulk_deployments" => true,
        "ListConnectorDefinitionVersions" | "list_connector_definition_versions" => true,
        "ListConnectorDefinitions" | "list_connector_definitions" => true,
        "ListCoreDefinitionVersions" | "list_core_definition_versions" => true,
        "ListCoreDefinitions" | "list_core_definitions" => true,
        "ListDeviceDefinitionVersions" | "list_device_definition_versions" => true,
        "ListDeviceDefinitions" | "list_device_definitions" => true,
        "ListFunctionDefinitionVersions" | "list_function_definition_versions" => true,
        "ListFunctionDefinitions" | "list_function_definitions" => true,
        "ListGroupVersions" | "list_group_versions" => true,
        "ListGroups" | "list_groups" => true,
        "ListLoggerDefinitionVersions" | "list_logger_definition_versions" => true,
        "ListLoggerDefinitions" | "list_logger_definitions" => true,
        "ListResourceDefinitionVersions" | "list_resource_definition_versions" => true,
        "ListResourceDefinitions" | "list_resource_definitions" => true,
        "ListSubscriptionDefinitionVersions" | "list_subscription_definition_versions" => true,
        "ListSubscriptionDefinitions" | "list_subscription_definitions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBulkDeployments" | "list_bulk_deployments" => op_list_bulk_deployments::invoke(context, input).await,
        "ListConnectorDefinitionVersions" | "list_connector_definition_versions" => op_list_connector_definition_versions::invoke(context, input).await,
        "ListConnectorDefinitions" | "list_connector_definitions" => op_list_connector_definitions::invoke(context, input).await,
        "ListCoreDefinitionVersions" | "list_core_definition_versions" => op_list_core_definition_versions::invoke(context, input).await,
        "ListCoreDefinitions" | "list_core_definitions" => op_list_core_definitions::invoke(context, input).await,
        "ListDeviceDefinitionVersions" | "list_device_definition_versions" => op_list_device_definition_versions::invoke(context, input).await,
        "ListDeviceDefinitions" | "list_device_definitions" => op_list_device_definitions::invoke(context, input).await,
        "ListFunctionDefinitionVersions" | "list_function_definition_versions" => op_list_function_definition_versions::invoke(context, input).await,
        "ListFunctionDefinitions" | "list_function_definitions" => op_list_function_definitions::invoke(context, input).await,
        "ListGroupVersions" | "list_group_versions" => op_list_group_versions::invoke(context, input).await,
        "ListGroups" | "list_groups" => op_list_groups::invoke(context, input).await,
        "ListLoggerDefinitionVersions" | "list_logger_definition_versions" => op_list_logger_definition_versions::invoke(context, input).await,
        "ListLoggerDefinitions" | "list_logger_definitions" => op_list_logger_definitions::invoke(context, input).await,
        "ListResourceDefinitionVersions" | "list_resource_definition_versions" => op_list_resource_definition_versions::invoke(context, input).await,
        "ListResourceDefinitions" | "list_resource_definitions" => op_list_resource_definitions::invoke(context, input).await,
        "ListSubscriptionDefinitionVersions" | "list_subscription_definition_versions" => op_list_subscription_definition_versions::invoke(context, input).await,
        "ListSubscriptionDefinitions" | "list_subscription_definitions" => op_list_subscription_definitions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "greengrass"))),
    }
}
