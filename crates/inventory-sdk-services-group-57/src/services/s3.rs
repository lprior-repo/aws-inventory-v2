use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "s3/op_list_buckets.rs"]
mod op_list_buckets;
#[path = "s3/op_list_directory_buckets.rs"]
mod op_list_directory_buckets;

fn client(context: &Context) -> Result<aws_sdk_s3::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3::Client>("aws_sdk_s3", context.max_body_bytes(), || {
        let config = aws_sdk_s3::config::Builder::from(context.sdk_config())
            .region(context.region().clone()).disable_s3_express_session_auth(true); // Inventory only uses S3 control-plane reads; session auth is unnecessary.
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()).force_path_style(true),
        None => config,
        };
        aws_sdk_s3::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBuckets" | "list_buckets" | "ListDirectoryBuckets" | "list_directory_buckets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBuckets" | "list_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_buckets::invoke(context, input)); future.await }
        "ListDirectoryBuckets" | "list_directory_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_directory_buckets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3"))),
    }
}
