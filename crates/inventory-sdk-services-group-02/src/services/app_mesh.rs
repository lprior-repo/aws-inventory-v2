use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "app_mesh/op_describe_mesh.rs"]
mod op_describe_mesh;
#[path = "app_mesh/op_describe_virtual_router.rs"]
mod op_describe_virtual_router;
#[path = "app_mesh/op_describe_virtual_service.rs"]
mod op_describe_virtual_service;
#[path = "app_mesh/op_list_gateway_routes.rs"]
mod op_list_gateway_routes;
#[path = "app_mesh/op_list_meshes.rs"]
mod op_list_meshes;
#[path = "app_mesh/op_list_routes.rs"]
mod op_list_routes;
#[path = "app_mesh/op_list_virtual_gateways.rs"]
mod op_list_virtual_gateways;
#[path = "app_mesh/op_list_virtual_nodes.rs"]
mod op_list_virtual_nodes;
#[path = "app_mesh/op_list_virtual_routers.rs"]
mod op_list_virtual_routers;
#[path = "app_mesh/op_list_virtual_services.rs"]
mod op_list_virtual_services;

fn client(context: &Context) -> Result<aws_sdk_appmesh::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appmesh::Client>("aws_sdk_appmesh", context.max_body_bytes(), || {
        let config = aws_sdk_appmesh::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appmesh::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeMesh" | "describe_mesh" => true,
        "DescribeVirtualRouter" | "describe_virtual_router" => true,
        "DescribeVirtualService" | "describe_virtual_service" => true,
        "ListGatewayRoutes" | "list_gateway_routes" => true,
        "ListMeshes" | "list_meshes" => true,
        "ListRoutes" | "list_routes" => true,
        "ListVirtualGateways" | "list_virtual_gateways" => true,
        "ListVirtualNodes" | "list_virtual_nodes" => true,
        "ListVirtualRouters" | "list_virtual_routers" => true,
        "ListVirtualServices" | "list_virtual_services" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeMesh" | "describe_mesh" => op_describe_mesh::invoke(context, input).await,
        "DescribeVirtualRouter" | "describe_virtual_router" => op_describe_virtual_router::invoke(context, input).await,
        "DescribeVirtualService" | "describe_virtual_service" => op_describe_virtual_service::invoke(context, input).await,
        "ListGatewayRoutes" | "list_gateway_routes" => op_list_gateway_routes::invoke(context, input).await,
        "ListMeshes" | "list_meshes" => op_list_meshes::invoke(context, input).await,
        "ListRoutes" | "list_routes" => op_list_routes::invoke(context, input).await,
        "ListVirtualGateways" | "list_virtual_gateways" => op_list_virtual_gateways::invoke(context, input).await,
        "ListVirtualNodes" | "list_virtual_nodes" => op_list_virtual_nodes::invoke(context, input).await,
        "ListVirtualRouters" | "list_virtual_routers" => op_list_virtual_routers::invoke(context, input).await,
        "ListVirtualServices" | "list_virtual_services" => op_list_virtual_services::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "app-mesh"))),
    }
}
