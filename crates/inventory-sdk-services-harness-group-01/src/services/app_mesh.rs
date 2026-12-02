use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "app_mesh/op_create_mesh.rs"]
mod op_create_mesh;
#[path = "app_mesh/op_create_virtual_node.rs"]
mod op_create_virtual_node;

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
    matches!(operation, "CreateMesh" | "create_mesh" | "CreateVirtualNode" | "create_virtual_node")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateMesh" | "create_mesh" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_mesh::invoke(context, input)); future.await }
        "CreateVirtualNode" | "create_virtual_node" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_virtual_node::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "app-mesh"))),
    }
}
