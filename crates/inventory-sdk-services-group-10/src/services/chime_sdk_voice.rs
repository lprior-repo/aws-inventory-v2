use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "chime_sdk_voice/op_get_sip_media_application.rs"]
mod op_get_sip_media_application;
#[path = "chime_sdk_voice/op_get_sip_rule.rs"]
mod op_get_sip_rule;
#[path = "chime_sdk_voice/op_get_voice_connector.rs"]
mod op_get_voice_connector;
#[path = "chime_sdk_voice/op_get_voice_connector_group.rs"]
mod op_get_voice_connector_group;
#[path = "chime_sdk_voice/op_list_phone_numbers.rs"]
mod op_list_phone_numbers;
#[path = "chime_sdk_voice/op_list_sip_media_applications.rs"]
mod op_list_sip_media_applications;
#[path = "chime_sdk_voice/op_list_sip_rules.rs"]
mod op_list_sip_rules;
#[path = "chime_sdk_voice/op_list_voice_connector_groups.rs"]
mod op_list_voice_connector_groups;
#[path = "chime_sdk_voice/op_list_voice_connectors.rs"]
mod op_list_voice_connectors;
#[path = "chime_sdk_voice/op_list_voice_profile_domains.rs"]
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
    match operation {
        "GetSipMediaApplication" | "get_sip_media_application" => true,
        "GetSipRule" | "get_sip_rule" => true,
        "GetVoiceConnector" | "get_voice_connector" => true,
        "GetVoiceConnectorGroup" | "get_voice_connector_group" => true,
        "ListPhoneNumbers" | "list_phone_numbers" => true,
        "ListSipMediaApplications" | "list_sip_media_applications" => true,
        "ListSipRules" | "list_sip_rules" => true,
        "ListVoiceConnectorGroups" | "list_voice_connector_groups" => true,
        "ListVoiceConnectors" | "list_voice_connectors" => true,
        "ListVoiceProfileDomains" | "list_voice_profile_domains" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetSipMediaApplication" | "get_sip_media_application" => op_get_sip_media_application::invoke(context, input).await,
        "GetSipRule" | "get_sip_rule" => op_get_sip_rule::invoke(context, input).await,
        "GetVoiceConnector" | "get_voice_connector" => op_get_voice_connector::invoke(context, input).await,
        "GetVoiceConnectorGroup" | "get_voice_connector_group" => op_get_voice_connector_group::invoke(context, input).await,
        "ListPhoneNumbers" | "list_phone_numbers" => op_list_phone_numbers::invoke(context, input).await,
        "ListSipMediaApplications" | "list_sip_media_applications" => op_list_sip_media_applications::invoke(context, input).await,
        "ListSipRules" | "list_sip_rules" => op_list_sip_rules::invoke(context, input).await,
        "ListVoiceConnectorGroups" | "list_voice_connector_groups" => op_list_voice_connector_groups::invoke(context, input).await,
        "ListVoiceConnectors" | "list_voice_connectors" => op_list_voice_connectors::invoke(context, input).await,
        "ListVoiceProfileDomains" | "list_voice_profile_domains" => op_list_voice_profile_domains::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime-sdk-voice"))),
    }
}
