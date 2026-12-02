use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeDaemon" | "describe_daemon" | "DescribeGateway" | "describe_gateway" | "DescribeGatewayRoute" | "describe_gateway_route" | "ListAccountSettings" | "list_account_settings" | "ListAttributes" | "list_attributes" | "ListClusters" | "list_clusters" | "ListContainerInstances" | "list_container_instances" | "ListDaemonDeployments" | "list_daemon_deployments" | "ListDaemonTaskDefinitions" | "list_daemon_task_definitions" | "ListDaemons" | "list_daemons" | "ListGatewayClusterAssociations" | "list_gateway_cluster_associations" | "ListGatewayRoutes" | "list_gateway_routes" | "ListGateways" | "list_gateways" | "ListServices" | "list_services" | "ListTaskDefinitionFamilies" | "list_task_definition_families" | "ListTaskDefinitions" | "list_task_definitions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDaemon" | "describe_daemon" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_daemon::invoke(context, input)); future.await }
        "DescribeGateway" | "describe_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_gateway::invoke(context, input)); future.await }
        "DescribeGatewayRoute" | "describe_gateway_route" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_gateway_route::invoke(context, input)); future.await }
        "ListAccountSettings" | "list_account_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_settings::invoke(context, input)); future.await }
        "ListAttributes" | "list_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_attributes::invoke(context, input)); future.await }
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListContainerInstances" | "list_container_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_container_instances::invoke(context, input)); future.await }
        "ListDaemonDeployments" | "list_daemon_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_daemon_deployments::invoke(context, input)); future.await }
        "ListDaemonTaskDefinitions" | "list_daemon_task_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_daemon_task_definitions::invoke(context, input)); future.await }
        "ListDaemons" | "list_daemons" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_daemons::invoke(context, input)); future.await }
        "ListGatewayClusterAssociations" | "list_gateway_cluster_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_cluster_associations::invoke(context, input)); future.await }
        "ListGatewayRoutes" | "list_gateway_routes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_routes::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        "ListTaskDefinitionFamilies" | "list_task_definition_families" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_task_definition_families::invoke(context, input)); future.await }
        "ListTaskDefinitions" | "list_task_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_task_definitions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecs"))),
    }
}
