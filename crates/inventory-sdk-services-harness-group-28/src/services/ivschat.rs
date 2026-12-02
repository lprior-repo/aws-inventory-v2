use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ivschat/op_create_logging_configuration.rs"]
mod op_create_logging_configuration;
#[path = "ivschat/op_create_room.rs"]
mod op_create_room;

fn client(context: &Context) -> Result<aws_sdk_ivschat::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ivschat::Client>("aws_sdk_ivschat", context.max_body_bytes(), || {
        let config = aws_sdk_ivschat::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ivschat::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateLoggingConfiguration" | "create_logging_configuration" | "CreateRoom" | "create_room")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLoggingConfiguration" | "create_logging_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_logging_configuration::invoke(context, input)); future.await }
        "CreateRoom" | "create_room" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_room::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivschat"))),
    }
}
