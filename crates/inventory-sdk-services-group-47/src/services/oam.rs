use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "oam/op_list_links.rs"]
mod op_list_links;
#[path = "oam/op_list_sinks.rs"]
mod op_list_sinks;

fn client(context: &Context) -> Result<aws_sdk_oam::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_oam::Client>("aws_sdk_oam", context.max_body_bytes(), || {
        let config = aws_sdk_oam::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_oam::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListLinks" | "list_links" | "ListSinks" | "list_sinks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListLinks" | "list_links" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_links::invoke(context, input)); future.await }
        "ListSinks" | "list_sinks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sinks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "oam"))),
    }
}
