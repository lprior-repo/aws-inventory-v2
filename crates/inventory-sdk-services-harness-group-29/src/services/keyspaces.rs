use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "keyspaces/op_create_keyspace.rs"]
mod op_create_keyspace;
#[path = "keyspaces/op_create_table.rs"]
mod op_create_table;
#[path = "keyspaces/op_create_type.rs"]
mod op_create_type;

fn client(context: &Context) -> Result<aws_sdk_keyspaces::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_keyspaces::Client>("aws_sdk_keyspaces", context.max_body_bytes(), || {
        let config = aws_sdk_keyspaces::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_keyspaces::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateKeyspace" | "create_keyspace" | "CreateTable" | "create_table" | "CreateType" | "create_type")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateKeyspace" | "create_keyspace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_keyspace::invoke(context, input)); future.await }
        "CreateTable" | "create_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_table::invoke(context, input)); future.await }
        "CreateType" | "create_type" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_type::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "keyspaces"))),
    }
}
