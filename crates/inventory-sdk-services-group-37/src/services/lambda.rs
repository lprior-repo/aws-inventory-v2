use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_capacity_provider;
mod op_get_code_signing_config;
mod op_get_event_source_mapping;
mod op_get_function_configuration;
mod op_list_aliases;
mod op_list_capacity_providers;
mod op_list_code_signing_configs;
mod op_list_event_source_mappings;
mod op_list_function_event_invoke_configs;
mod op_list_function_url_configs;
mod op_list_function_versions_by_capacity_provider;
mod op_list_functions;
mod op_list_functions_by_code_signing_config;
mod op_list_layer_versions;
mod op_list_layers;
mod op_list_provisioned_concurrency_configs;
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
