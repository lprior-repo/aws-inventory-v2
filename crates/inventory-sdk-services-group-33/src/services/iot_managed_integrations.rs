use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListAccountAssociations" | "list_account_associations" => true,
        "ListCloudConnectors" | "list_cloud_connectors" => true,
        "ListConnectorDestinations" | "list_connector_destinations" => true,
        "ListCredentialLockers" | "list_credential_lockers" => true,
        "ListDestinations" | "list_destinations" => true,
        "ListEventLogConfigurations" | "list_event_log_configurations" => true,
        "ListManagedThings" | "list_managed_things" => true,
        "ListNotificationConfigurations" | "list_notification_configurations" => true,
        "ListOtaTaskConfigurations" | "list_ota_task_configurations" => true,
        "ListOtaTasks" | "list_ota_tasks" => true,
        "ListProvisioningProfiles" | "list_provisioning_profiles" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccountAssociations" | "list_account_associations" => op_list_account_associations::invoke(context, input).await,
        "ListCloudConnectors" | "list_cloud_connectors" => op_list_cloud_connectors::invoke(context, input).await,
        "ListConnectorDestinations" | "list_connector_destinations" => op_list_connector_destinations::invoke(context, input).await,
        "ListCredentialLockers" | "list_credential_lockers" => op_list_credential_lockers::invoke(context, input).await,
        "ListDestinations" | "list_destinations" => op_list_destinations::invoke(context, input).await,
        "ListEventLogConfigurations" | "list_event_log_configurations" => op_list_event_log_configurations::invoke(context, input).await,
        "ListManagedThings" | "list_managed_things" => op_list_managed_things::invoke(context, input).await,
        "ListNotificationConfigurations" | "list_notification_configurations" => op_list_notification_configurations::invoke(context, input).await,
        "ListOtaTaskConfigurations" | "list_ota_task_configurations" => op_list_ota_task_configurations::invoke(context, input).await,
        "ListOtaTasks" | "list_ota_tasks" => op_list_ota_tasks::invoke(context, input).await,
        "ListProvisioningProfiles" | "list_provisioning_profiles" => op_list_provisioning_profiles::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-managed-integrations"))),
    }
}
