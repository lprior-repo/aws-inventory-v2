use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "keyspaces/op_get_table.rs"]
mod op_get_table;
#[path = "keyspaces/op_list_keyspaces.rs"]
mod op_list_keyspaces;
#[path = "keyspaces/op_list_tables.rs"]
mod op_list_tables;
#[path = "keyspaces/op_list_types.rs"]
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
    match operation {
        "GetTable" | "get_table" => true,
        "ListKeyspaces" | "list_keyspaces" => true,
        "ListTables" | "list_tables" => true,
        "ListTypes" | "list_types" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetTable" | "get_table" => op_get_table::invoke(context, input).await,
        "ListKeyspaces" | "list_keyspaces" => op_list_keyspaces::invoke(context, input).await,
        "ListTables" | "list_tables" => op_list_tables::invoke(context, input).await,
        "ListTypes" | "list_types" => op_list_types::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "keyspaces"))),
    }
}
