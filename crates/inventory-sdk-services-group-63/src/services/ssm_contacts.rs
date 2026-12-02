use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListContactChannels" | "list_contact_channels" | "ListContacts" | "list_contacts" | "ListEngagements" | "list_engagements" | "ListPageResolutions" | "list_page_resolutions" | "ListPagesByContact" | "list_pages_by_contact" | "ListPagesByEngagement" | "list_pages_by_engagement" | "ListRotationOverrides" | "list_rotation_overrides" | "ListRotations" | "list_rotations" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListContactChannels" | "list_contact_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contact_channels::invoke(context, input)); future.await }
        "ListContacts" | "list_contacts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contacts::invoke(context, input)); future.await }
        "ListEngagements" | "list_engagements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_engagements::invoke(context, input)); future.await }
        "ListPageResolutions" | "list_page_resolutions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_page_resolutions::invoke(context, input)); future.await }
        "ListPagesByContact" | "list_pages_by_contact" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pages_by_contact::invoke(context, input)); future.await }
        "ListPagesByEngagement" | "list_pages_by_engagement" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pages_by_engagement::invoke(context, input)); future.await }
        "ListRotationOverrides" | "list_rotation_overrides" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rotation_overrides::invoke(context, input)); future.await }
        "ListRotations" | "list_rotations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rotations::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-contacts"))),
    }
}
