use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudfront/op_create_cache_policy.rs"]
mod op_create_cache_policy;
#[path = "cloudfront/op_create_cloud_front_origin_access_identity.rs"]
mod op_create_cloud_front_origin_access_identity;
#[path = "cloudfront/op_create_connection_group.rs"]
mod op_create_connection_group;
#[path = "cloudfront/op_create_key_group.rs"]
mod op_create_key_group;
#[path = "cloudfront/op_create_key_value_store.rs"]
mod op_create_key_value_store;
#[path = "cloudfront/op_create_origin_access_control.rs"]
mod op_create_origin_access_control;
#[path = "cloudfront/op_create_origin_request_policy.rs"]
mod op_create_origin_request_policy;
#[path = "cloudfront/op_create_response_headers_policy.rs"]
mod op_create_response_headers_policy;

fn client(context: &Context) -> Result<aws_sdk_cloudfront::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudfront::Client>("aws_sdk_cloudfront", context.max_body_bytes(), || {
        let config = aws_sdk_cloudfront::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudfront::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCachePolicy" | "create_cache_policy" | "CreateCloudFrontOriginAccessIdentity" | "create_cloud_front_origin_access_identity" | "CreateConnectionGroup" | "create_connection_group" | "CreateKeyGroup" | "create_key_group" | "CreateKeyValueStore" | "create_key_value_store" | "CreateOriginAccessControl" | "create_origin_access_control" | "CreateOriginRequestPolicy" | "create_origin_request_policy" | "CreateResponseHeadersPolicy" | "create_response_headers_policy")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCachePolicy" | "create_cache_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cache_policy::invoke(context, input)); future.await }
        "CreateCloudFrontOriginAccessIdentity" | "create_cloud_front_origin_access_identity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cloud_front_origin_access_identity::invoke(context, input)); future.await }
        "CreateConnectionGroup" | "create_connection_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connection_group::invoke(context, input)); future.await }
        "CreateKeyGroup" | "create_key_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_key_group::invoke(context, input)); future.await }
        "CreateKeyValueStore" | "create_key_value_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_key_value_store::invoke(context, input)); future.await }
        "CreateOriginAccessControl" | "create_origin_access_control" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_origin_access_control::invoke(context, input)); future.await }
        "CreateOriginRequestPolicy" | "create_origin_request_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_origin_request_policy::invoke(context, input)); future.await }
        "CreateResponseHeadersPolicy" | "create_response_headers_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_response_headers_policy::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudfront"))),
    }
}
