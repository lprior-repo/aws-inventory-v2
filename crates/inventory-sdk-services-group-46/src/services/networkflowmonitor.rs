use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "networkflowmonitor/op_list_monitors.rs"]
mod op_list_monitors;
#[path = "networkflowmonitor/op_list_performance_monitors.rs"]
mod op_list_performance_monitors;
#[path = "networkflowmonitor/op_list_scopes.rs"]
mod op_list_scopes;

fn client(context: &Context) -> Result<aws_sdk_networkflowmonitor::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_networkflowmonitor::Client>("aws_sdk_networkflowmonitor", context.max_body_bytes(), || {
        let config = aws_sdk_networkflowmonitor::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_networkflowmonitor::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListMonitors" | "list_monitors" | "ListPerformanceMonitors" | "list_performance_monitors" | "ListScopes" | "list_scopes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListMonitors" | "list_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_monitors::invoke(context, input)); future.await }
        "ListPerformanceMonitors" | "list_performance_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_performance_monitors::invoke(context, input)); future.await }
        "ListScopes" | "list_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scopes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkflowmonitor"))),
    }
}
