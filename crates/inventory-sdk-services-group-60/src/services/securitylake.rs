use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "securitylake/op_list_data_lakes.rs"]
mod op_list_data_lakes;
#[path = "securitylake/op_list_subscribers.rs"]
mod op_list_subscribers;
#[path = "securitylake/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_securitylake::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_securitylake::Client>("aws_sdk_securitylake", context.max_body_bytes(), || {
        let config = aws_sdk_securitylake::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_securitylake::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDataLakes" | "list_data_lakes" => true,
        "ListSubscribers" | "list_subscribers" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataLakes" | "list_data_lakes" => op_list_data_lakes::invoke(context, input).await,
        "ListSubscribers" | "list_subscribers" => op_list_subscribers::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "securitylake"))),
    }
}
