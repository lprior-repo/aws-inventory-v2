use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rum/op_get_app_monitor.rs"]
mod op_get_app_monitor;
#[path = "rum/op_list_app_monitors.rs"]
mod op_list_app_monitors;

fn client(context: &Context) -> Result<aws_sdk_rum::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rum::Client>("aws_sdk_rum", context.max_body_bytes(), || {
        let config = aws_sdk_rum::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rum::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAppMonitor" | "get_app_monitor" | "ListAppMonitors" | "list_app_monitors")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAppMonitor" | "get_app_monitor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_app_monitor::invoke(context, input)); future.await }
        "ListAppMonitors" | "list_app_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_app_monitors::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rum"))),
    }
}
