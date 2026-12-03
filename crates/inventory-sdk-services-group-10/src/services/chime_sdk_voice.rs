use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_sip_media_application;
mod op_get_sip_rule;
mod op_get_voice_connector;
mod op_get_voice_connector_group;
mod op_list_phone_numbers;
mod op_list_sip_media_applications;
mod op_list_sip_rules;
mod op_list_voice_connector_groups;
mod op_list_voice_connectors;
mod op_list_voice_profile_domains;

fn client(context: &Context) -> Result<aws_sdk_chimesdkvoice::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chimesdkvoice::Client>("aws_sdk_chimesdkvoice", context.max_body_bytes(), || {
        let config = aws_sdk_chimesdkvoice::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chimesdkvoice::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetSipMediaApplication" | "get_sip_media_application" | "GetSipRule" | "get_sip_rule" | "GetVoiceConnector" | "get_voice_connector" | "GetVoiceConnectorGroup" | "get_voice_connector_group" | "ListPhoneNumbers" | "list_phone_numbers" | "ListSipMediaApplications" | "list_sip_media_applications" | "ListSipRules" | "list_sip_rules" | "ListVoiceConnectorGroups" | "list_voice_connector_groups" | "ListVoiceConnectors" | "list_voice_connectors" | "ListVoiceProfileDomains" | "list_voice_profile_domains")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetSipMediaApplication" | "get_sip_media_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_sip_media_application::invoke(context, input)); future.await }
        "GetSipRule" | "get_sip_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_sip_rule::invoke(context, input)); future.await }
        "GetVoiceConnector" | "get_voice_connector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_voice_connector::invoke(context, input)); future.await }
        "GetVoiceConnectorGroup" | "get_voice_connector_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_voice_connector_group::invoke(context, input)); future.await }
        "ListPhoneNumbers" | "list_phone_numbers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_phone_numbers::invoke(context, input)); future.await }
        "ListSipMediaApplications" | "list_sip_media_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sip_media_applications::invoke(context, input)); future.await }
        "ListSipRules" | "list_sip_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sip_rules::invoke(context, input)); future.await }
        "ListVoiceConnectorGroups" | "list_voice_connector_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_voice_connector_groups::invoke(context, input)); future.await }
        "ListVoiceConnectors" | "list_voice_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_voice_connectors::invoke(context, input)); future.await }
        "ListVoiceProfileDomains" | "list_voice_profile_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_voice_profile_domains::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime-sdk-voice"))),
    }
}
