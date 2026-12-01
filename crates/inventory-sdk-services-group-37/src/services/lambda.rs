use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lambda/op_get_capacity_provider.rs"]
mod op_get_capacity_provider;
#[path = "lambda/op_get_code_signing_config.rs"]
mod op_get_code_signing_config;
#[path = "lambda/op_get_event_source_mapping.rs"]
mod op_get_event_source_mapping;
#[path = "lambda/op_get_function_configuration.rs"]
mod op_get_function_configuration;
#[path = "lambda/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "lambda/op_list_capacity_providers.rs"]
mod op_list_capacity_providers;
#[path = "lambda/op_list_code_signing_configs.rs"]
mod op_list_code_signing_configs;
#[path = "lambda/op_list_event_source_mappings.rs"]
mod op_list_event_source_mappings;
#[path = "lambda/op_list_function_event_invoke_configs.rs"]
mod op_list_function_event_invoke_configs;
#[path = "lambda/op_list_function_url_configs.rs"]
mod op_list_function_url_configs;
#[path = "lambda/op_list_function_versions_by_capacity_provider.rs"]
mod op_list_function_versions_by_capacity_provider;
#[path = "lambda/op_list_functions.rs"]
mod op_list_functions;
#[path = "lambda/op_list_functions_by_code_signing_config.rs"]
mod op_list_functions_by_code_signing_config;
#[path = "lambda/op_list_layer_versions.rs"]
mod op_list_layer_versions;
#[path = "lambda/op_list_layers.rs"]
mod op_list_layers;
#[path = "lambda/op_list_provisioned_concurrency_configs.rs"]
mod op_list_provisioned_concurrency_configs;
#[path = "lambda/op_list_versions_by_function.rs"]
mod op_list_versions_by_function;

fn client(context: &Context) -> Result<aws_sdk_lambda::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lambda::Client>("aws_sdk_lambda", context.max_body_bytes(), || {
        let config = aws_sdk_lambda::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lambda::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetCapacityProvider" | "get_capacity_provider" => true,
        "GetCodeSigningConfig" | "get_code_signing_config" => true,
        "GetEventSourceMapping" | "get_event_source_mapping" => true,
        "GetFunctionConfiguration" | "get_function_configuration" => true,
        "ListAliases" | "list_aliases" => true,
        "ListCapacityProviders" | "list_capacity_providers" => true,
        "ListCodeSigningConfigs" | "list_code_signing_configs" => true,
        "ListEventSourceMappings" | "list_event_source_mappings" => true,
        "ListFunctionEventInvokeConfigs" | "list_function_event_invoke_configs" => true,
        "ListFunctionUrlConfigs" | "list_function_url_configs" => true,
        "ListFunctionVersionsByCapacityProvider" | "list_function_versions_by_capacity_provider" => true,
        "ListFunctions" | "list_functions" => true,
        "ListFunctionsByCodeSigningConfig" | "list_functions_by_code_signing_config" => true,
        "ListLayerVersions" | "list_layer_versions" => true,
        "ListLayers" | "list_layers" => true,
        "ListProvisionedConcurrencyConfigs" | "list_provisioned_concurrency_configs" => true,
        "ListVersionsByFunction" | "list_versions_by_function" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCapacityProvider" | "get_capacity_provider" => op_get_capacity_provider::invoke(context, input).await,
        "GetCodeSigningConfig" | "get_code_signing_config" => op_get_code_signing_config::invoke(context, input).await,
        "GetEventSourceMapping" | "get_event_source_mapping" => op_get_event_source_mapping::invoke(context, input).await,
        "GetFunctionConfiguration" | "get_function_configuration" => op_get_function_configuration::invoke(context, input).await,
        "ListAliases" | "list_aliases" => op_list_aliases::invoke(context, input).await,
        "ListCapacityProviders" | "list_capacity_providers" => op_list_capacity_providers::invoke(context, input).await,
        "ListCodeSigningConfigs" | "list_code_signing_configs" => op_list_code_signing_configs::invoke(context, input).await,
        "ListEventSourceMappings" | "list_event_source_mappings" => op_list_event_source_mappings::invoke(context, input).await,
        "ListFunctionEventInvokeConfigs" | "list_function_event_invoke_configs" => op_list_function_event_invoke_configs::invoke(context, input).await,
        "ListFunctionUrlConfigs" | "list_function_url_configs" => op_list_function_url_configs::invoke(context, input).await,
        "ListFunctionVersionsByCapacityProvider" | "list_function_versions_by_capacity_provider" => op_list_function_versions_by_capacity_provider::invoke(context, input).await,
        "ListFunctions" | "list_functions" => op_list_functions::invoke(context, input).await,
        "ListFunctionsByCodeSigningConfig" | "list_functions_by_code_signing_config" => op_list_functions_by_code_signing_config::invoke(context, input).await,
        "ListLayerVersions" | "list_layer_versions" => op_list_layer_versions::invoke(context, input).await,
        "ListLayers" | "list_layers" => op_list_layers::invoke(context, input).await,
        "ListProvisionedConcurrencyConfigs" | "list_provisioned_concurrency_configs" => op_list_provisioned_concurrency_configs::invoke(context, input).await,
        "ListVersionsByFunction" | "list_versions_by_function" => op_list_versions_by_function::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda"))),
    }
}
