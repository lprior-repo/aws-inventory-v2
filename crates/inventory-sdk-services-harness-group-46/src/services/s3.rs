use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()).force_path_style(true),
        None => config,
        };
        aws_sdk_s3::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateBucket" | "create_bucket" => true,
        "PutBucketPolicy" | "put_bucket_policy" => true,
        "PutBucketVersioning" | "put_bucket_versioning" => true,
        "PutObject" | "put_object" => true,
        "PutPublicAccessBlock" | "put_public_access_block" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBucket" | "create_bucket" => op_create_bucket::invoke(context, input).await,
        "PutBucketPolicy" | "put_bucket_policy" => op_put_bucket_policy::invoke(context, input).await,
        "PutBucketVersioning" | "put_bucket_versioning" => op_put_bucket_versioning::invoke(context, input).await,
        "PutObject" | "put_object" => op_put_object::invoke(context, input).await,
        "PutPublicAccessBlock" | "put_public_access_block" => op_put_public_access_block::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3"))),
    }
}
