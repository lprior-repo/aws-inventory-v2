use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sns/op_get_data_protection_policy.rs"]
mod op_get_data_protection_policy;
#[path = "sns/op_get_subscription_attributes.rs"]
mod op_get_subscription_attributes;
#[path = "sns/op_get_topic_attributes.rs"]
mod op_get_topic_attributes;
#[path = "sns/op_list_origination_numbers.rs"]
mod op_list_origination_numbers;
#[path = "sns/op_list_platform_applications.rs"]
mod op_list_platform_applications;
#[path = "sns/op_list_subscriptions.rs"]
mod op_list_subscriptions;
#[path = "sns/op_list_subscriptions_by_topic.rs"]
mod op_list_subscriptions_by_topic;
#[path = "sns/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "sns/op_list_topics.rs"]
mod op_list_topics;

fn client(context: &Context) -> Result<aws_sdk_sns::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sns::Client>("aws_sdk_sns", context.max_body_bytes(), || {
        let config = aws_sdk_sns::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sns::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetDataProtectionPolicy" | "get_data_protection_policy" | "GetSubscriptionAttributes" | "get_subscription_attributes" | "GetTopicAttributes" | "get_topic_attributes" | "ListOriginationNumbers" | "list_origination_numbers" | "ListPlatformApplications" | "list_platform_applications" | "ListSubscriptions" | "list_subscriptions" | "ListSubscriptionsByTopic" | "list_subscriptions_by_topic" | "ListTagsForResource" | "list_tags_for_resource" | "ListTopics" | "list_topics")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDataProtectionPolicy" | "get_data_protection_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_data_protection_policy::invoke(context, input)); future.await }
        "GetSubscriptionAttributes" | "get_subscription_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_subscription_attributes::invoke(context, input)); future.await }
        "GetTopicAttributes" | "get_topic_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_topic_attributes::invoke(context, input)); future.await }
        "ListOriginationNumbers" | "list_origination_numbers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_origination_numbers::invoke(context, input)); future.await }
        "ListPlatformApplications" | "list_platform_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_platform_applications::invoke(context, input)); future.await }
        "ListSubscriptions" | "list_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscriptions::invoke(context, input)); future.await }
        "ListSubscriptionsByTopic" | "list_subscriptions_by_topic" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscriptions_by_topic::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTopics" | "list_topics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topics::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sns"))),
    }
}
