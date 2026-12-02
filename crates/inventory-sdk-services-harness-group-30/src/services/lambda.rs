use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lambda/op_create_alias.rs"]
mod op_create_alias;
#[path = "lambda/op_create_capacity_provider.rs"]
mod op_create_capacity_provider;
#[path = "lambda/op_create_code_signing_config.rs"]
mod op_create_code_signing_config;
#[path = "lambda/op_create_event_source_mapping.rs"]
mod op_create_event_source_mapping;
#[path = "lambda/op_create_function.rs"]
mod op_create_function;
#[path = "lambda/op_publish_layer_version.rs"]
mod op_publish_layer_version;
#[path = "lambda/op_publish_version.rs"]
mod op_publish_version;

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
    matches!(operation, "CreateAlias" | "create_alias" | "CreateCapacityProvider" | "create_capacity_provider" | "CreateCodeSigningConfig" | "create_code_signing_config" | "CreateEventSourceMapping" | "create_event_source_mapping" | "CreateFunction" | "create_function" | "PublishLayerVersion" | "publish_layer_version" | "PublishVersion" | "publish_version")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAlias" | "create_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_alias::invoke(context, input)); future.await }
        "CreateCapacityProvider" | "create_capacity_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_capacity_provider::invoke(context, input)); future.await }
        "CreateCodeSigningConfig" | "create_code_signing_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_code_signing_config::invoke(context, input)); future.await }
        "CreateEventSourceMapping" | "create_event_source_mapping" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_source_mapping::invoke(context, input)); future.await }
        "CreateFunction" | "create_function" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_function::invoke(context, input)); future.await }
        "PublishLayerVersion" | "publish_layer_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_publish_layer_version::invoke(context, input)); future.await }
        "PublishVersion" | "publish_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_publish_version::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda"))),
    }
}
