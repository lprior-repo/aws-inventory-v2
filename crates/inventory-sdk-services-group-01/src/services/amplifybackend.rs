use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "amplifybackend/op_list_s3_buckets.rs"]
mod op_list_s3_buckets;

fn client(context: &Context) -> Result<aws_sdk_amplifybackend::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_amplifybackend::Client>("aws_sdk_amplifybackend", context.max_body_bytes(), || {
        let config = aws_sdk_amplifybackend::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_amplifybackend::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListS3Buckets" | "list_s3_buckets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListS3Buckets" | "list_s3_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_s3_buckets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amplifybackend"))),
    }
}
