use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "notifications/op_list_event_rules.rs"]
mod op_list_event_rules;
#[path = "notifications/op_list_managed_notification_channel_associations.rs"]
mod op_list_managed_notification_channel_associations;
#[path = "notifications/op_list_managed_notification_configurations.rs"]
mod op_list_managed_notification_configurations;
#[path = "notifications/op_list_notification_configurations.rs"]
mod op_list_notification_configurations;
#[path = "notifications/op_list_notification_hubs.rs"]
mod op_list_notification_hubs;

fn client(context: &Context) -> Result<aws_sdk_notifications::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_notifications::Client>("aws_sdk_notifications", context.max_body_bytes(), || {
        let config = aws_sdk_notifications::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_notifications::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListEventRules" | "list_event_rules" | "ListManagedNotificationChannelAssociations" | "list_managed_notification_channel_associations" | "ListManagedNotificationConfigurations" | "list_managed_notification_configurations" | "ListNotificationConfigurations" | "list_notification_configurations" | "ListNotificationHubs" | "list_notification_hubs")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEventRules" | "list_event_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_rules::invoke(context, input)); future.await }
        "ListManagedNotificationChannelAssociations" | "list_managed_notification_channel_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_notification_channel_associations::invoke(context, input)); future.await }
        "ListManagedNotificationConfigurations" | "list_managed_notification_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_notification_configurations::invoke(context, input)); future.await }
        "ListNotificationConfigurations" | "list_notification_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notification_configurations::invoke(context, input)); future.await }
        "ListNotificationHubs" | "list_notification_hubs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notification_hubs::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "notifications"))),
    }
}
