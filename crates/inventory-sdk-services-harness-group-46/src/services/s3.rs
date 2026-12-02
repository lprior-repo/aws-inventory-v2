use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "s3/op_create_bucket.rs"]
mod op_create_bucket;
#[path = "s3/op_put_bucket_policy.rs"]
mod op_put_bucket_policy;
#[path = "s3/op_put_bucket_versioning.rs"]
mod op_put_bucket_versioning;
#[path = "s3/op_put_object.rs"]
mod op_put_object;
#[path = "s3/op_put_public_access_block.rs"]
mod op_put_public_access_block;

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
    matches!(operation, "CreateBucket" | "create_bucket" | "PutBucketPolicy" | "put_bucket_policy" | "PutBucketVersioning" | "put_bucket_versioning" | "PutObject" | "put_object" | "PutPublicAccessBlock" | "put_public_access_block")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBucket" | "create_bucket" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bucket::invoke(context, input)); future.await }
        "PutBucketPolicy" | "put_bucket_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_bucket_policy::invoke(context, input)); future.await }
        "PutBucketVersioning" | "put_bucket_versioning" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_bucket_versioning::invoke(context, input)); future.await }
        "PutObject" | "put_object" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_object::invoke(context, input)); future.await }
        "PutPublicAccessBlock" | "put_public_access_block" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_public_access_block::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3"))),
    }
}
