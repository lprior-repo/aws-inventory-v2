use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetNotificationChannel" | "get_notification_channel" | "ListAppsLists" | "list_apps_lists" | "ListPolicies" | "list_policies" | "ListProtocolsLists" | "list_protocols_lists" | "ListResourceSetResources" | "list_resource_set_resources" | "ListResourceSets" | "list_resource_sets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetNotificationChannel" | "get_notification_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_notification_channel::invoke(context, input)); future.await }
        "ListAppsLists" | "list_apps_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apps_lists::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListProtocolsLists" | "list_protocols_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_protocols_lists::invoke(context, input)); future.await }
        "ListResourceSetResources" | "list_resource_set_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_set_resources::invoke(context, input)); future.await }
        "ListResourceSets" | "list_resource_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_sets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fms"))),
    }
}
