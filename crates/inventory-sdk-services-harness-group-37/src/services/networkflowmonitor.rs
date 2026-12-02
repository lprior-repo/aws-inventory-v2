use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "networkflowmonitor/op_create_monitor.rs"]
mod op_create_monitor;
#[path = "networkflowmonitor/op_create_scope.rs"]
mod op_create_scope;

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
    matches!(operation, "CreateMonitor" | "create_monitor" | "CreateScope" | "create_scope")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateMonitor" | "create_monitor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_monitor::invoke(context, input)); future.await }
        "CreateScope" | "create_scope" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scope::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkflowmonitor"))),
    }
}
