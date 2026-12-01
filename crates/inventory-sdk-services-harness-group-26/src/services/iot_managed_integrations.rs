use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iot_managed_integrations/op_create_account_association.rs"]
mod op_create_account_association;
#[path = "iot_managed_integrations/op_create_cloud_connector.rs"]
mod op_create_cloud_connector;
#[path = "iot_managed_integrations/op_create_connector_destination.rs"]
mod op_create_connector_destination;
#[path = "iot_managed_integrations/op_create_credential_locker.rs"]
mod op_create_credential_locker;
#[path = "iot_managed_integrations/op_create_event_log_configuration.rs"]
mod op_create_event_log_configuration;
#[path = "iot_managed_integrations/op_create_managed_thing.rs"]
mod op_create_managed_thing;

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
        "CreateAccountAssociation" | "create_account_association" => true,
        "CreateCloudConnector" | "create_cloud_connector" => true,
        "CreateConnectorDestination" | "create_connector_destination" => true,
        "CreateCredentialLocker" | "create_credential_locker" => true,
        "CreateEventLogConfiguration" | "create_event_log_configuration" => true,
        "CreateManagedThing" | "create_managed_thing" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccountAssociation" | "create_account_association" => op_create_account_association::invoke(context, input).await,
        "CreateCloudConnector" | "create_cloud_connector" => op_create_cloud_connector::invoke(context, input).await,
        "CreateConnectorDestination" | "create_connector_destination" => op_create_connector_destination::invoke(context, input).await,
        "CreateCredentialLocker" | "create_credential_locker" => op_create_credential_locker::invoke(context, input).await,
        "CreateEventLogConfiguration" | "create_event_log_configuration" => op_create_event_log_configuration::invoke(context, input).await,
        "CreateManagedThing" | "create_managed_thing" => op_create_managed_thing::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-managed-integrations"))),
    }
}
