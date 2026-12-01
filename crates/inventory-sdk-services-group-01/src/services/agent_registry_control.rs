use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "agent_registry_control/op_get_publisher.rs"]
mod op_get_publisher;
#[path = "agent_registry_control/op_list_publisher_associations.rs"]
mod op_list_publisher_associations;
#[path = "agent_registry_control/op_list_publishers.rs"]
mod op_list_publishers;
#[path = "agent_registry_control/op_list_registries.rs"]
mod op_list_registries;

fn client(context: &Context) -> Result<aws_sdk_agentregistrycontrol::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_agentregistrycontrol::Client>("aws_sdk_agentregistrycontrol", context.max_body_bytes(), || {
        let config = aws_sdk_agentregistrycontrol::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_agentregistrycontrol::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetPublisher" | "get_publisher" => true,
        "ListPublisherAssociations" | "list_publisher_associations" => true,
        "ListPublishers" | "list_publishers" => true,
        "ListRegistries" | "list_registries" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetPublisher" | "get_publisher" => op_get_publisher::invoke(context, input).await,
        "ListPublisherAssociations" | "list_publisher_associations" => op_list_publisher_associations::invoke(context, input).await,
        "ListPublishers" | "list_publishers" => op_list_publishers::invoke(context, input).await,
        "ListRegistries" | "list_registries" => op_list_registries::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "agent-registry-control"))),
    }
}
