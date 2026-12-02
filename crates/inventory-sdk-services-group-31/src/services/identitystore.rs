use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "identitystore/op_describe_identity_store.rs"]
mod op_describe_identity_store;
#[path = "identitystore/op_list_groups.rs"]
mod op_list_groups;
#[path = "identitystore/op_list_identity_stores.rs"]
mod op_list_identity_stores;

fn client(context: &Context) -> Result<aws_sdk_identitystore::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_identitystore::Client>("aws_sdk_identitystore", context.max_body_bytes(), || {
        let config = aws_sdk_identitystore::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_identitystore::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeIdentityStore" | "describe_identity_store" | "ListGroups" | "list_groups" | "ListIdentityStores" | "list_identity_stores")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeIdentityStore" | "describe_identity_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_identity_store::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListIdentityStores" | "list_identity_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_stores::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "identitystore"))),
    }
}
