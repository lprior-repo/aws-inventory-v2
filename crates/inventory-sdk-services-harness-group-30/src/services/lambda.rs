use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateAlias" | "create_alias" => true,
        "CreateCapacityProvider" | "create_capacity_provider" => true,
        "CreateCodeSigningConfig" | "create_code_signing_config" => true,
        "CreateEventSourceMapping" | "create_event_source_mapping" => true,
        "CreateFunction" | "create_function" => true,
        "PublishLayerVersion" | "publish_layer_version" => true,
        "PublishVersion" | "publish_version" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAlias" | "create_alias" => op_create_alias::invoke(context, input).await,
        "CreateCapacityProvider" | "create_capacity_provider" => op_create_capacity_provider::invoke(context, input).await,
        "CreateCodeSigningConfig" | "create_code_signing_config" => op_create_code_signing_config::invoke(context, input).await,
        "CreateEventSourceMapping" | "create_event_source_mapping" => op_create_event_source_mapping::invoke(context, input).await,
        "CreateFunction" | "create_function" => op_create_function::invoke(context, input).await,
        "PublishLayerVersion" | "publish_layer_version" => op_publish_layer_version::invoke(context, input).await,
        "PublishVersion" | "publish_version" => op_publish_version::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda"))),
    }
}
