use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bcm_data_exports/op_list_exports.rs"]
mod op_list_exports;

fn client(context: &Context) -> Result<aws_sdk_bcmdataexports::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bcmdataexports::Client>("aws_sdk_bcmdataexports", context.max_body_bytes(), || {
        let config = aws_sdk_bcmdataexports::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bcmdataexports::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListExports" | "list_exports")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListExports" | "list_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_exports::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bcm-data-exports"))),
    }
}
