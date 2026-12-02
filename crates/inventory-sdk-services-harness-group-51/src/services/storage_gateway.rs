use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "storage_gateway/op_activate_gateway.rs"]
mod op_activate_gateway;
#[path = "storage_gateway/op_create_nfs_file_share.rs"]
mod op_create_nfs_file_share;

fn client(context: &Context) -> Result<aws_sdk_storagegateway::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_storagegateway::Client>("aws_sdk_storagegateway", context.max_body_bytes(), || {
        let config = aws_sdk_storagegateway::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_storagegateway::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ActivateGateway" | "activate_gateway" | "CreateNFSFileShare" | "create_nfs_file_share")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ActivateGateway" | "activate_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_activate_gateway::invoke(context, input)); future.await }
        "CreateNFSFileShare" | "create_nfs_file_share" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_nfs_file_share::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "storage-gateway"))),
    }
}
