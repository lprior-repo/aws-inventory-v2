use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iot_managed_integrations/op_list_account_associations.rs"]
mod op_list_account_associations;
#[path = "iot_managed_integrations/op_list_cloud_connectors.rs"]
mod op_list_cloud_connectors;
#[path = "iot_managed_integrations/op_list_connector_destinations.rs"]
mod op_list_connector_destinations;
#[path = "iot_managed_integrations/op_list_credential_lockers.rs"]
mod op_list_credential_lockers;
#[path = "iot_managed_integrations/op_list_destinations.rs"]
mod op_list_destinations;
#[path = "iot_managed_integrations/op_list_event_log_configurations.rs"]
mod op_list_event_log_configurations;
#[path = "iot_managed_integrations/op_list_managed_things.rs"]
mod op_list_managed_things;
#[path = "iot_managed_integrations/op_list_notification_configurations.rs"]
mod op_list_notification_configurations;
#[path = "iot_managed_integrations/op_list_ota_task_configurations.rs"]
mod op_list_ota_task_configurations;
#[path = "iot_managed_integrations/op_list_ota_tasks.rs"]
mod op_list_ota_tasks;
#[path = "iot_managed_integrations/op_list_provisioning_profiles.rs"]
mod op_list_provisioning_profiles;

fn client(context: &Context) -> Result<aws_sdk_iotmanagedintegrations::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotmanagedintegrations::Client>("aws_sdk_iotmanagedintegrations", context.max_body_bytes(), || {
        let config = aws_sdk_iotmanagedintegrations::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotmanagedintegrations::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAccountAssociations" | "list_account_associations" | "ListCloudConnectors" | "list_cloud_connectors" | "ListConnectorDestinations" | "list_connector_destinations" | "ListCredentialLockers" | "list_credential_lockers" | "ListDestinations" | "list_destinations" | "ListEventLogConfigurations" | "list_event_log_configurations" | "ListManagedThings" | "list_managed_things" | "ListNotificationConfigurations" | "list_notification_configurations" | "ListOtaTaskConfigurations" | "list_ota_task_configurations" | "ListOtaTasks" | "list_ota_tasks" | "ListProvisioningProfiles" | "list_provisioning_profiles")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccountAssociations" | "list_account_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_associations::invoke(context, input)); future.await }
        "ListCloudConnectors" | "list_cloud_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cloud_connectors::invoke(context, input)); future.await }
        "ListConnectorDestinations" | "list_connector_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connector_destinations::invoke(context, input)); future.await }
        "ListCredentialLockers" | "list_credential_lockers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_credential_lockers::invoke(context, input)); future.await }
        "ListDestinations" | "list_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_destinations::invoke(context, input)); future.await }
        "ListEventLogConfigurations" | "list_event_log_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_log_configurations::invoke(context, input)); future.await }
        "ListManagedThings" | "list_managed_things" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_things::invoke(context, input)); future.await }
        "ListNotificationConfigurations" | "list_notification_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notification_configurations::invoke(context, input)); future.await }
        "ListOtaTaskConfigurations" | "list_ota_task_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ota_task_configurations::invoke(context, input)); future.await }
        "ListOtaTasks" | "list_ota_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ota_tasks::invoke(context, input)); future.await }
        "ListProvisioningProfiles" | "list_provisioning_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioning_profiles::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-managed-integrations"))),
    }
}
