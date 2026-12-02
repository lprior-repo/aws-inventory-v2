use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetCapacityProvider" | "get_capacity_provider" | "GetCodeSigningConfig" | "get_code_signing_config" | "GetEventSourceMapping" | "get_event_source_mapping" | "GetFunctionConfiguration" | "get_function_configuration" | "ListAliases" | "list_aliases" | "ListCapacityProviders" | "list_capacity_providers" | "ListCodeSigningConfigs" | "list_code_signing_configs" | "ListEventSourceMappings" | "list_event_source_mappings" | "ListFunctionEventInvokeConfigs" | "list_function_event_invoke_configs" | "ListFunctionUrlConfigs" | "list_function_url_configs" | "ListFunctionVersionsByCapacityProvider" | "list_function_versions_by_capacity_provider" | "ListFunctions" | "list_functions" | "ListFunctionsByCodeSigningConfig" | "list_functions_by_code_signing_config" | "ListLayerVersions" | "list_layer_versions" | "ListLayers" | "list_layers" | "ListProvisionedConcurrencyConfigs" | "list_provisioned_concurrency_configs" | "ListVersionsByFunction" | "list_versions_by_function")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCapacityProvider" | "get_capacity_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_capacity_provider::invoke(context, input)); future.await }
        "GetCodeSigningConfig" | "get_code_signing_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_code_signing_config::invoke(context, input)); future.await }
        "GetEventSourceMapping" | "get_event_source_mapping" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_event_source_mapping::invoke(context, input)); future.await }
        "GetFunctionConfiguration" | "get_function_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_function_configuration::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListCapacityProviders" | "list_capacity_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capacity_providers::invoke(context, input)); future.await }
        "ListCodeSigningConfigs" | "list_code_signing_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_code_signing_configs::invoke(context, input)); future.await }
        "ListEventSourceMappings" | "list_event_source_mappings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_source_mappings::invoke(context, input)); future.await }
        "ListFunctionEventInvokeConfigs" | "list_function_event_invoke_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_function_event_invoke_configs::invoke(context, input)); future.await }
        "ListFunctionUrlConfigs" | "list_function_url_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_function_url_configs::invoke(context, input)); future.await }
        "ListFunctionVersionsByCapacityProvider" | "list_function_versions_by_capacity_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_function_versions_by_capacity_provider::invoke(context, input)); future.await }
        "ListFunctions" | "list_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_functions::invoke(context, input)); future.await }
        "ListFunctionsByCodeSigningConfig" | "list_functions_by_code_signing_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_functions_by_code_signing_config::invoke(context, input)); future.await }
        "ListLayerVersions" | "list_layer_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_layer_versions::invoke(context, input)); future.await }
        "ListLayers" | "list_layers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_layers::invoke(context, input)); future.await }
        "ListProvisionedConcurrencyConfigs" | "list_provisioned_concurrency_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioned_concurrency_configs::invoke(context, input)); future.await }
        "ListVersionsByFunction" | "list_versions_by_function" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_versions_by_function::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda"))),
    }
}
