use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "devops_guru/op_list_notification_channels.rs"]
mod op_list_notification_channels;

fn client(context: &Context) -> Result<aws_sdk_devopsguru::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_devopsguru::Client>("aws_sdk_devopsguru", context.max_body_bytes(), || {
        let config = aws_sdk_devopsguru::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_devopsguru::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListNotificationChannels" | "list_notification_channels")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListNotificationChannels" | "list_notification_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notification_channels::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "devops-guru"))),
    }
}
