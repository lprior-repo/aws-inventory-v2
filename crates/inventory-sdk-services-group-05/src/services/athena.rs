use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "athena/op_list_capacity_reservations.rs"]
mod op_list_capacity_reservations;
#[path = "athena/op_list_data_catalogs.rs"]
mod op_list_data_catalogs;
#[path = "athena/op_list_databases.rs"]
mod op_list_databases;
#[path = "athena/op_list_named_queries.rs"]
mod op_list_named_queries;
#[path = "athena/op_list_prepared_statements.rs"]
mod op_list_prepared_statements;
#[path = "athena/op_list_work_groups.rs"]
mod op_list_work_groups;

fn client(context: &Context) -> Result<aws_sdk_athena::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_athena::Client>("aws_sdk_athena", context.max_body_bytes(), || {
        let config = aws_sdk_athena::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_athena::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListCapacityReservations" | "list_capacity_reservations" | "ListDataCatalogs" | "list_data_catalogs" | "ListDatabases" | "list_databases" | "ListNamedQueries" | "list_named_queries" | "ListPreparedStatements" | "list_prepared_statements" | "ListWorkGroups" | "list_work_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCapacityReservations" | "list_capacity_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capacity_reservations::invoke(context, input)); future.await }
        "ListDataCatalogs" | "list_data_catalogs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_catalogs::invoke(context, input)); future.await }
        "ListDatabases" | "list_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_databases::invoke(context, input)); future.await }
        "ListNamedQueries" | "list_named_queries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_named_queries::invoke(context, input)); future.await }
        "ListPreparedStatements" | "list_prepared_statements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_prepared_statements::invoke(context, input)); future.await }
        "ListWorkGroups" | "list_work_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_work_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "athena"))),
    }
}
