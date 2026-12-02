use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "internetmonitor/op_get_monitor.rs"]
mod op_get_monitor;
#[path = "internetmonitor/op_list_monitors.rs"]
mod op_list_monitors;

fn client(context: &Context) -> Result<aws_sdk_internetmonitor::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_internetmonitor::Client>("aws_sdk_internetmonitor", context.max_body_bytes(), || {
        let config = aws_sdk_internetmonitor::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_internetmonitor::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetMonitor" | "get_monitor" | "ListMonitors" | "list_monitors")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetMonitor" | "get_monitor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_monitor::invoke(context, input)); future.await }
        "ListMonitors" | "list_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_monitors::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "internetmonitor"))),
    }
}
