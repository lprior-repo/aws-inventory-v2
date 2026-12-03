use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_table;
mod op_list_keyspaces;
mod op_list_tables;
mod op_list_types;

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
    matches!(operation, "GetTable" | "get_table" | "ListKeyspaces" | "list_keyspaces" | "ListTables" | "list_tables" | "ListTypes" | "list_types")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetTable" | "get_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_table::invoke(context, input)); future.await }
        "ListKeyspaces" | "list_keyspaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_keyspaces::invoke(context, input)); future.await }
        "ListTables" | "list_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tables::invoke(context, input)); future.await }
        "ListTypes" | "list_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_types::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "keyspaces"))),
    }
}
