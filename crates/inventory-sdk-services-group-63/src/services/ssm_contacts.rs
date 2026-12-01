use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ssm_contacts/op_list_contact_channels.rs"]
mod op_list_contact_channels;
#[path = "ssm_contacts/op_list_contacts.rs"]
mod op_list_contacts;
#[path = "ssm_contacts/op_list_engagements.rs"]
mod op_list_engagements;
#[path = "ssm_contacts/op_list_page_resolutions.rs"]
mod op_list_page_resolutions;
#[path = "ssm_contacts/op_list_pages_by_contact.rs"]
mod op_list_pages_by_contact;
#[path = "ssm_contacts/op_list_pages_by_engagement.rs"]
mod op_list_pages_by_engagement;
#[path = "ssm_contacts/op_list_rotation_overrides.rs"]
mod op_list_rotation_overrides;
#[path = "ssm_contacts/op_list_rotations.rs"]
mod op_list_rotations;
#[path = "ssm_contacts/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_ssmcontacts::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssmcontacts::Client>("aws_sdk_ssmcontacts", context.max_body_bytes(), || {
        let config = aws_sdk_ssmcontacts::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssmcontacts::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListContactChannels" | "list_contact_channels" => true,
        "ListContacts" | "list_contacts" => true,
        "ListEngagements" | "list_engagements" => true,
        "ListPageResolutions" | "list_page_resolutions" => true,
        "ListPagesByContact" | "list_pages_by_contact" => true,
        "ListPagesByEngagement" | "list_pages_by_engagement" => true,
        "ListRotationOverrides" | "list_rotation_overrides" => true,
        "ListRotations" | "list_rotations" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListContactChannels" | "list_contact_channels" => op_list_contact_channels::invoke(context, input).await,
        "ListContacts" | "list_contacts" => op_list_contacts::invoke(context, input).await,
        "ListEngagements" | "list_engagements" => op_list_engagements::invoke(context, input).await,
        "ListPageResolutions" | "list_page_resolutions" => op_list_page_resolutions::invoke(context, input).await,
        "ListPagesByContact" | "list_pages_by_contact" => op_list_pages_by_contact::invoke(context, input).await,
        "ListPagesByEngagement" | "list_pages_by_engagement" => op_list_pages_by_engagement::invoke(context, input).await,
        "ListRotationOverrides" | "list_rotation_overrides" => op_list_rotation_overrides::invoke(context, input).await,
        "ListRotations" | "list_rotations" => op_list_rotations::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-contacts"))),
    }
}
