use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "pinpoint_sms_voice_v2/op_describe_configuration_sets.rs"]
mod op_describe_configuration_sets;
#[path = "pinpoint_sms_voice_v2/op_describe_notify_configurations.rs"]
mod op_describe_notify_configurations;
#[path = "pinpoint_sms_voice_v2/op_describe_opt_out_lists.rs"]
mod op_describe_opt_out_lists;
#[path = "pinpoint_sms_voice_v2/op_describe_phone_numbers.rs"]
mod op_describe_phone_numbers;
#[path = "pinpoint_sms_voice_v2/op_describe_pools.rs"]
mod op_describe_pools;
#[path = "pinpoint_sms_voice_v2/op_describe_protect_configurations.rs"]
mod op_describe_protect_configurations;
#[path = "pinpoint_sms_voice_v2/op_describe_rcs_agents.rs"]
mod op_describe_rcs_agents;
#[path = "pinpoint_sms_voice_v2/op_describe_registrations.rs"]
mod op_describe_registrations;
#[path = "pinpoint_sms_voice_v2/op_describe_sender_ids.rs"]
mod op_describe_sender_ids;
#[path = "pinpoint_sms_voice_v2/op_describe_verified_destination_numbers.rs"]
mod op_describe_verified_destination_numbers;

fn client(context: &Context) -> Result<aws_sdk_pinpointsmsvoicev2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pinpointsmsvoicev2::Client>("aws_sdk_pinpointsmsvoicev2", context.max_body_bytes(), || {
        let config = aws_sdk_pinpointsmsvoicev2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pinpointsmsvoicev2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeConfigurationSets" | "describe_configuration_sets" => true,
        "DescribeNotifyConfigurations" | "describe_notify_configurations" => true,
        "DescribeOptOutLists" | "describe_opt_out_lists" => true,
        "DescribePhoneNumbers" | "describe_phone_numbers" => true,
        "DescribePools" | "describe_pools" => true,
        "DescribeProtectConfigurations" | "describe_protect_configurations" => true,
        "DescribeRcsAgents" | "describe_rcs_agents" => true,
        "DescribeRegistrations" | "describe_registrations" => true,
        "DescribeSenderIds" | "describe_sender_ids" => true,
        "DescribeVerifiedDestinationNumbers" | "describe_verified_destination_numbers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConfigurationSets" | "describe_configuration_sets" => op_describe_configuration_sets::invoke(context, input).await,
        "DescribeNotifyConfigurations" | "describe_notify_configurations" => op_describe_notify_configurations::invoke(context, input).await,
        "DescribeOptOutLists" | "describe_opt_out_lists" => op_describe_opt_out_lists::invoke(context, input).await,
        "DescribePhoneNumbers" | "describe_phone_numbers" => op_describe_phone_numbers::invoke(context, input).await,
        "DescribePools" | "describe_pools" => op_describe_pools::invoke(context, input).await,
        "DescribeProtectConfigurations" | "describe_protect_configurations" => op_describe_protect_configurations::invoke(context, input).await,
        "DescribeRcsAgents" | "describe_rcs_agents" => op_describe_rcs_agents::invoke(context, input).await,
        "DescribeRegistrations" | "describe_registrations" => op_describe_registrations::invoke(context, input).await,
        "DescribeSenderIds" | "describe_sender_ids" => op_describe_sender_ids::invoke(context, input).await,
        "DescribeVerifiedDestinationNumbers" | "describe_verified_destination_numbers" => op_describe_verified_destination_numbers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pinpoint-sms-voice-v2"))),
    }
}
