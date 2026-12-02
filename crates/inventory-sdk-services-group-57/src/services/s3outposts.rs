use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "s3outposts/op_list_endpoints.rs"]
mod op_list_endpoints;
#[path = "s3outposts/op_list_outposts_with_s3.rs"]
mod op_list_outposts_with_s3;

fn client(context: &Context) -> Result<aws_sdk_s3outposts::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3outposts::Client>("aws_sdk_s3outposts", context.max_body_bytes(), || {
        let config = aws_sdk_s3outposts::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3outposts::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListEndpoints" | "list_endpoints" | "ListOutpostsWithS3" | "list_outposts_with_s3")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEndpoints" | "list_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoints::invoke(context, input)); future.await }
        "ListOutpostsWithS3" | "list_outposts_with_s3" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_outposts_with_s3::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3outposts"))),
    }
}
