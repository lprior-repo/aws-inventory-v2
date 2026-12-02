use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "rum/op_create_app_monitor.rs"]
mod op_create_app_monitor;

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
    matches!(operation, "CreateAppMonitor" | "create_app_monitor")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAppMonitor" | "create_app_monitor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_app_monitor::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rum"))),
    }
}
