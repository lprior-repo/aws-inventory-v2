use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "chatbot/op_describe_chime_webhook_configurations.rs"]
mod op_describe_chime_webhook_configurations;
#[path = "chatbot/op_describe_slack_channel_configurations.rs"]
mod op_describe_slack_channel_configurations;
#[path = "chatbot/op_list_custom_actions.rs"]
mod op_list_custom_actions;
#[path = "chatbot/op_list_microsoft_teams_channel_configurations.rs"]
mod op_list_microsoft_teams_channel_configurations;

fn client(context: &Context) -> Result<aws_sdk_chatbot::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chatbot::Client>("aws_sdk_chatbot", context.max_body_bytes(), || {
        let config = aws_sdk_chatbot::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chatbot::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeChimeWebhookConfigurations" | "describe_chime_webhook_configurations" => true,
        "DescribeSlackChannelConfigurations" | "describe_slack_channel_configurations" => true,
        "ListCustomActions" | "list_custom_actions" => true,
        "ListMicrosoftTeamsChannelConfigurations" | "list_microsoft_teams_channel_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeChimeWebhookConfigurations" | "describe_chime_webhook_configurations" => op_describe_chime_webhook_configurations::invoke(context, input).await,
        "DescribeSlackChannelConfigurations" | "describe_slack_channel_configurations" => op_describe_slack_channel_configurations::invoke(context, input).await,
        "ListCustomActions" | "list_custom_actions" => op_list_custom_actions::invoke(context, input).await,
        "ListMicrosoftTeamsChannelConfigurations" | "list_microsoft_teams_channel_configurations" => op_list_microsoft_teams_channel_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chatbot"))),
    }
}
