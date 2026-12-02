use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediapackage/op_list_origin_endpoints.rs"]
mod op_list_origin_endpoints;

fn client(context: &Context) -> Result<aws_sdk_mediapackage::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediapackage::Client>("aws_sdk_mediapackage", context.max_body_bytes(), || {
        let config = aws_sdk_mediapackage::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediapackage::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListOriginEndpoints" | "list_origin_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListOriginEndpoints" | "list_origin_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_origin_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackage"))),
    }
}
