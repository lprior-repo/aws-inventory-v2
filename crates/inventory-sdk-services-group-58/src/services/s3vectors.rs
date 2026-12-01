use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "s3vectors/op_list_indexes.rs"]
mod op_list_indexes;
#[path = "s3vectors/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "s3vectors/op_list_vector_buckets.rs"]
mod op_list_vector_buckets;

fn client(context: &Context) -> Result<aws_sdk_s3vectors::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3vectors::Client>("aws_sdk_s3vectors", context.max_body_bytes(), || {
        let config = aws_sdk_s3vectors::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3vectors::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListIndexes" | "list_indexes" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListVectorBuckets" | "list_vector_buckets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIndexes" | "list_indexes" => op_list_indexes::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListVectorBuckets" | "list_vector_buckets" => op_list_vector_buckets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3vectors"))),
    }
}
