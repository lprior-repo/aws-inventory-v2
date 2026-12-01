use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetDataProtectionPolicy" | "get_data_protection_policy" => true,
        "GetSubscriptionAttributes" | "get_subscription_attributes" => true,
        "GetTopicAttributes" | "get_topic_attributes" => true,
        "ListOriginationNumbers" | "list_origination_numbers" => true,
        "ListPlatformApplications" | "list_platform_applications" => true,
        "ListSubscriptions" | "list_subscriptions" => true,
        "ListSubscriptionsByTopic" | "list_subscriptions_by_topic" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTopics" | "list_topics" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDataProtectionPolicy" | "get_data_protection_policy" => op_get_data_protection_policy::invoke(context, input).await,
        "GetSubscriptionAttributes" | "get_subscription_attributes" => op_get_subscription_attributes::invoke(context, input).await,
        "GetTopicAttributes" | "get_topic_attributes" => op_get_topic_attributes::invoke(context, input).await,
        "ListOriginationNumbers" | "list_origination_numbers" => op_list_origination_numbers::invoke(context, input).await,
        "ListPlatformApplications" | "list_platform_applications" => op_list_platform_applications::invoke(context, input).await,
        "ListSubscriptions" | "list_subscriptions" => op_list_subscriptions::invoke(context, input).await,
        "ListSubscriptionsByTopic" | "list_subscriptions_by_topic" => op_list_subscriptions_by_topic::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTopics" | "list_topics" => op_list_topics::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sns"))),
    }
}
