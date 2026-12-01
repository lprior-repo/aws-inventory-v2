use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "sqs/op_get_queue_attributes.rs"]
mod op_get_queue_attributes;
#[path = "sqs/op_list_queue_tags.rs"]
mod op_list_queue_tags;
#[path = "sqs/op_list_queues.rs"]
mod op_list_queues;

fn client(context: &Context) -> Result<aws_sdk_sqs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sqs::Client>("aws_sdk_sqs", context.max_body_bytes(), || {
        let config = aws_sdk_sqs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sqs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetQueueAttributes" | "get_queue_attributes" => true,
        "ListQueueTags" | "list_queue_tags" => true,
        "ListQueues" | "list_queues" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetQueueAttributes" | "get_queue_attributes" => op_get_queue_attributes::invoke(context, input).await,
        "ListQueueTags" | "list_queue_tags" => op_list_queue_tags::invoke(context, input).await,
        "ListQueues" | "list_queues" => op_list_queues::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sqs"))),
    }
}
