use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeConfigurationSets" | "describe_configuration_sets" | "DescribeNotifyConfigurations" | "describe_notify_configurations" | "DescribeOptOutLists" | "describe_opt_out_lists" | "DescribePhoneNumbers" | "describe_phone_numbers" | "DescribePools" | "describe_pools" | "DescribeProtectConfigurations" | "describe_protect_configurations" | "DescribeRcsAgents" | "describe_rcs_agents" | "DescribeRegistrations" | "describe_registrations" | "DescribeSenderIds" | "describe_sender_ids" | "DescribeVerifiedDestinationNumbers" | "describe_verified_destination_numbers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConfigurationSets" | "describe_configuration_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_configuration_sets::invoke(context, input)); future.await }
        "DescribeNotifyConfigurations" | "describe_notify_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_notify_configurations::invoke(context, input)); future.await }
        "DescribeOptOutLists" | "describe_opt_out_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_opt_out_lists::invoke(context, input)); future.await }
        "DescribePhoneNumbers" | "describe_phone_numbers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_phone_numbers::invoke(context, input)); future.await }
        "DescribePools" | "describe_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pools::invoke(context, input)); future.await }
        "DescribeProtectConfigurations" | "describe_protect_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_protect_configurations::invoke(context, input)); future.await }
        "DescribeRcsAgents" | "describe_rcs_agents" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_rcs_agents::invoke(context, input)); future.await }
        "DescribeRegistrations" | "describe_registrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_registrations::invoke(context, input)); future.await }
        "DescribeSenderIds" | "describe_sender_ids" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_sender_ids::invoke(context, input)); future.await }
        "DescribeVerifiedDestinationNumbers" | "describe_verified_destination_numbers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_destination_numbers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pinpoint-sms-voice-v2"))),
    }
}
