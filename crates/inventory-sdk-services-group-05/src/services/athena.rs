use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListCapacityReservations" | "list_capacity_reservations" => true,
        "ListDataCatalogs" | "list_data_catalogs" => true,
        "ListDatabases" | "list_databases" => true,
        "ListNamedQueries" | "list_named_queries" => true,
        "ListPreparedStatements" | "list_prepared_statements" => true,
        "ListWorkGroups" | "list_work_groups" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCapacityReservations" | "list_capacity_reservations" => op_list_capacity_reservations::invoke(context, input).await,
        "ListDataCatalogs" | "list_data_catalogs" => op_list_data_catalogs::invoke(context, input).await,
        "ListDatabases" | "list_databases" => op_list_databases::invoke(context, input).await,
        "ListNamedQueries" | "list_named_queries" => op_list_named_queries::invoke(context, input).await,
        "ListPreparedStatements" | "list_prepared_statements" => op_list_prepared_statements::invoke(context, input).await,
        "ListWorkGroups" | "list_work_groups" => op_list_work_groups::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "athena"))),
    }
}
