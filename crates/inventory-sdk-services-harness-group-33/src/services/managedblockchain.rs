use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_create_accessor;
mod op_create_network;
mod op_get_accessor;
mod op_get_member;
mod op_get_network;

fn client(context: &Context) -> Result<aws_sdk_managedblockchain::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_managedblockchain::Client>("aws_sdk_managedblockchain", context.max_body_bytes(), || {
        let config = aws_sdk_managedblockchain::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_managedblockchain::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAccessor" | "create_accessor" | "CreateNetwork" | "create_network" | "GetAccessor" | "get_accessor" | "GetMember" | "get_member" | "GetNetwork" | "get_network")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccessor" | "create_accessor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_accessor::invoke(context, input)); future.await }
        "CreateNetwork" | "create_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_network::invoke(context, input)); future.await }
        "GetAccessor" | "get_accessor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_accessor::invoke(context, input)); future.await }
        "GetMember" | "get_member" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_member::invoke(context, input)); future.await }
        "GetNetwork" | "get_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_network::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "managedblockchain"))),
    }
}
