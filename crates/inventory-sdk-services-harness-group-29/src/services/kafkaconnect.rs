use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kafkaconnect/op_create_custom_plugin.rs"]
mod op_create_custom_plugin;
#[path = "kafkaconnect/op_create_worker_configuration.rs"]
mod op_create_worker_configuration;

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
    matches!(operation, "CreateCustomPlugin" | "create_custom_plugin" | "CreateWorkerConfiguration" | "create_worker_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCustomPlugin" | "create_custom_plugin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_custom_plugin::invoke(context, input)); future.await }
        "CreateWorkerConfiguration" | "create_worker_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_worker_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafkaconnect"))),
    }
}
