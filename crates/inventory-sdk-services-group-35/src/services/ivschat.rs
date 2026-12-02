use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ivschat/op_list_logging_configurations.rs"]
mod op_list_logging_configurations;
#[path = "ivschat/op_list_rooms.rs"]
mod op_list_rooms;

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
    matches!(operation, "ListLoggingConfigurations" | "list_logging_configurations" | "ListRooms" | "list_rooms")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListLoggingConfigurations" | "list_logging_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_logging_configurations::invoke(context, input)); future.await }
        "ListRooms" | "list_rooms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rooms::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivschat"))),
    }
}
