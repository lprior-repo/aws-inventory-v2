use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_contact_channels;
mod op_list_contacts;
mod op_list_engagements;
mod op_list_page_resolutions;
mod op_list_pages_by_contact;
mod op_list_pages_by_engagement;
mod op_list_rotation_overrides;
mod op_list_rotations;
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
