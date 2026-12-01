use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ecs/op_describe_daemon.rs"]
mod op_describe_daemon;
#[path = "ecs/op_describe_gateway.rs"]
mod op_describe_gateway;
#[path = "ecs/op_describe_gateway_route.rs"]
mod op_describe_gateway_route;
#[path = "ecs/op_list_account_settings.rs"]
mod op_list_account_settings;
#[path = "ecs/op_list_attributes.rs"]
mod op_list_attributes;
#[path = "ecs/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "ecs/op_list_container_instances.rs"]
mod op_list_container_instances;
#[path = "ecs/op_list_daemon_deployments.rs"]
mod op_list_daemon_deployments;
#[path = "ecs/op_list_daemon_task_definitions.rs"]
mod op_list_daemon_task_definitions;
#[path = "ecs/op_list_daemons.rs"]
mod op_list_daemons;
#[path = "ecs/op_list_gateway_cluster_associations.rs"]
mod op_list_gateway_cluster_associations;
#[path = "ecs/op_list_gateway_routes.rs"]
mod op_list_gateway_routes;
#[path = "ecs/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "ecs/op_list_services.rs"]
mod op_list_services;
#[path = "ecs/op_list_task_definition_families.rs"]
mod op_list_task_definition_families;
#[path = "ecs/op_list_task_definitions.rs"]
mod op_list_task_definitions;

fn client(context: &Context) -> Result<aws_sdk_ecs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ecs::Client>("aws_sdk_ecs", context.max_body_bytes(), || {
        let config = aws_sdk_ecs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ecs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeDaemon" | "describe_daemon" => true,
        "DescribeGateway" | "describe_gateway" => true,
        "DescribeGatewayRoute" | "describe_gateway_route" => true,
        "ListAccountSettings" | "list_account_settings" => true,
        "ListAttributes" | "list_attributes" => true,
        "ListClusters" | "list_clusters" => true,
        "ListContainerInstances" | "list_container_instances" => true,
        "ListDaemonDeployments" | "list_daemon_deployments" => true,
        "ListDaemonTaskDefinitions" | "list_daemon_task_definitions" => true,
        "ListDaemons" | "list_daemons" => true,
        "ListGatewayClusterAssociations" | "list_gateway_cluster_associations" => true,
        "ListGatewayRoutes" | "list_gateway_routes" => true,
        "ListGateways" | "list_gateways" => true,
        "ListServices" | "list_services" => true,
        "ListTaskDefinitionFamilies" | "list_task_definition_families" => true,
        "ListTaskDefinitions" | "list_task_definitions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDaemon" | "describe_daemon" => op_describe_daemon::invoke(context, input).await,
        "DescribeGateway" | "describe_gateway" => op_describe_gateway::invoke(context, input).await,
        "DescribeGatewayRoute" | "describe_gateway_route" => op_describe_gateway_route::invoke(context, input).await,
        "ListAccountSettings" | "list_account_settings" => op_list_account_settings::invoke(context, input).await,
        "ListAttributes" | "list_attributes" => op_list_attributes::invoke(context, input).await,
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListContainerInstances" | "list_container_instances" => op_list_container_instances::invoke(context, input).await,
        "ListDaemonDeployments" | "list_daemon_deployments" => op_list_daemon_deployments::invoke(context, input).await,
        "ListDaemonTaskDefinitions" | "list_daemon_task_definitions" => op_list_daemon_task_definitions::invoke(context, input).await,
        "ListDaemons" | "list_daemons" => op_list_daemons::invoke(context, input).await,
        "ListGatewayClusterAssociations" | "list_gateway_cluster_associations" => op_list_gateway_cluster_associations::invoke(context, input).await,
        "ListGatewayRoutes" | "list_gateway_routes" => op_list_gateway_routes::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        "ListTaskDefinitionFamilies" | "list_task_definition_families" => op_list_task_definition_families::invoke(context, input).await,
        "ListTaskDefinitions" | "list_task_definitions" => op_list_task_definitions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecs"))),
    }
}
