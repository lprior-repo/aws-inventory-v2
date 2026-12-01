use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "fms/op_get_notification_channel.rs"]
mod op_get_notification_channel;
#[path = "fms/op_list_apps_lists.rs"]
mod op_list_apps_lists;
#[path = "fms/op_list_policies.rs"]
mod op_list_policies;
#[path = "fms/op_list_protocols_lists.rs"]
mod op_list_protocols_lists;
#[path = "fms/op_list_resource_set_resources.rs"]
mod op_list_resource_set_resources;
#[path = "fms/op_list_resource_sets.rs"]
mod op_list_resource_sets;

fn client(context: &Context) -> Result<aws_sdk_fms::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_fms::Client>("aws_sdk_fms", context.max_body_bytes(), || {
        let config = aws_sdk_fms::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_fms::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetNotificationChannel" | "get_notification_channel" => true,
        "ListAppsLists" | "list_apps_lists" => true,
        "ListPolicies" | "list_policies" => true,
        "ListProtocolsLists" | "list_protocols_lists" => true,
        "ListResourceSetResources" | "list_resource_set_resources" => true,
        "ListResourceSets" | "list_resource_sets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetNotificationChannel" | "get_notification_channel" => op_get_notification_channel::invoke(context, input).await,
        "ListAppsLists" | "list_apps_lists" => op_list_apps_lists::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListProtocolsLists" | "list_protocols_lists" => op_list_protocols_lists::invoke(context, input).await,
        "ListResourceSetResources" | "list_resource_set_resources" => op_list_resource_set_resources::invoke(context, input).await,
        "ListResourceSets" | "list_resource_sets" => op_list_resource_sets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fms"))),
    }
}
