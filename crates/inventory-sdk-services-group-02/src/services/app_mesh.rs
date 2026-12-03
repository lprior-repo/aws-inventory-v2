use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_mesh;
mod op_describe_virtual_router;
mod op_describe_virtual_service;
mod op_list_gateway_routes;
mod op_list_meshes;
mod op_list_routes;
mod op_list_virtual_gateways;
mod op_list_virtual_nodes;
mod op_list_virtual_routers;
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
    matches!(operation, "DescribeMesh" | "describe_mesh" | "DescribeVirtualRouter" | "describe_virtual_router" | "DescribeVirtualService" | "describe_virtual_service" | "ListGatewayRoutes" | "list_gateway_routes" | "ListMeshes" | "list_meshes" | "ListRoutes" | "list_routes" | "ListVirtualGateways" | "list_virtual_gateways" | "ListVirtualNodes" | "list_virtual_nodes" | "ListVirtualRouters" | "list_virtual_routers" | "ListVirtualServices" | "list_virtual_services")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeMesh" | "describe_mesh" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_mesh::invoke(context, input)); future.await }
        "DescribeVirtualRouter" | "describe_virtual_router" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_router::invoke(context, input)); future.await }
        "DescribeVirtualService" | "describe_virtual_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_service::invoke(context, input)); future.await }
        "ListGatewayRoutes" | "list_gateway_routes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_routes::invoke(context, input)); future.await }
        "ListMeshes" | "list_meshes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_meshes::invoke(context, input)); future.await }
        "ListRoutes" | "list_routes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_routes::invoke(context, input)); future.await }
        "ListVirtualGateways" | "list_virtual_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_gateways::invoke(context, input)); future.await }
        "ListVirtualNodes" | "list_virtual_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_nodes::invoke(context, input)); future.await }
        "ListVirtualRouters" | "list_virtual_routers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_routers::invoke(context, input)); future.await }
        "ListVirtualServices" | "list_virtual_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_services::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "app-mesh"))),
    }
}
