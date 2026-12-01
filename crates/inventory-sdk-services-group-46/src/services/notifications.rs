use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListEventRules" | "list_event_rules" => true,
        "ListManagedNotificationChannelAssociations" | "list_managed_notification_channel_associations" => true,
        "ListManagedNotificationConfigurations" | "list_managed_notification_configurations" => true,
        "ListNotificationConfigurations" | "list_notification_configurations" => true,
        "ListNotificationHubs" | "list_notification_hubs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEventRules" | "list_event_rules" => op_list_event_rules::invoke(context, input).await,
        "ListManagedNotificationChannelAssociations" | "list_managed_notification_channel_associations" => op_list_managed_notification_channel_associations::invoke(context, input).await,
        "ListManagedNotificationConfigurations" | "list_managed_notification_configurations" => op_list_managed_notification_configurations::invoke(context, input).await,
        "ListNotificationConfigurations" | "list_notification_configurations" => op_list_notification_configurations::invoke(context, input).await,
        "ListNotificationHubs" | "list_notification_hubs" => op_list_notification_hubs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "notifications"))),
    }
}
