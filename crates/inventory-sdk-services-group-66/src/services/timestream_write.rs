use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "timestream_write/op_describe_batch_load_task.rs"]
mod op_describe_batch_load_task;
#[path = "timestream_write/op_describe_database.rs"]
mod op_describe_database;
#[path = "timestream_write/op_describe_endpoints.rs"]
mod op_describe_endpoints;
#[path = "timestream_write/op_describe_table.rs"]
mod op_describe_table;
#[path = "timestream_write/op_list_batch_load_tasks.rs"]
mod op_list_batch_load_tasks;
#[path = "timestream_write/op_list_databases.rs"]
mod op_list_databases;
#[path = "timestream_write/op_list_tables.rs"]
mod op_list_tables;
#[path = "timestream_write/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

async fn client(context: &Context) -> Result<aws_sdk_timestreamwrite::Client, SdkServiceError> {
    if context.endpoint_url().is_some() {
        return context.sdk_client::<aws_sdk_timestreamwrite::Client>("aws_sdk_timestreamwrite", context.max_body_bytes(), || {
            let config = aws_sdk_timestreamwrite::config::Builder::from(context.sdk_config())
                .region(context.region().clone());
            let config = match context.endpoint_url() {
                Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
            };
            aws_sdk_timestreamwrite::Client::from_conf(config.build())
        });
    }
    context.sdk_client_with_reloader("aws_sdk_timestreamwrite", context.max_body_bytes(), || async {
        let config = aws_sdk_timestreamwrite::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let client = aws_sdk_timestreamwrite::Client::from_conf(config.build());
        let (client, reloader) = client.with_endpoint_discovery_enabled().await
            .map_err(|error| SdkServiceError::internal(error.to_string()))?;
        Ok((client, reloader.reload_task()))
    }).await
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeBatchLoadTask" | "describe_batch_load_task" => true,
        "DescribeDatabase" | "describe_database" => true,
        "DescribeEndpoints" | "describe_endpoints" => true,
        "DescribeTable" | "describe_table" => true,
        "ListBatchLoadTasks" | "list_batch_load_tasks" => true,
        "ListDatabases" | "list_databases" => true,
        "ListTables" | "list_tables" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBatchLoadTask" | "describe_batch_load_task" => op_describe_batch_load_task::invoke(context, input).await,
        "DescribeDatabase" | "describe_database" => op_describe_database::invoke(context, input).await,
        "DescribeEndpoints" | "describe_endpoints" => op_describe_endpoints::invoke(context, input).await,
        "DescribeTable" | "describe_table" => op_describe_table::invoke(context, input).await,
        "ListBatchLoadTasks" | "list_batch_load_tasks" => op_list_batch_load_tasks::invoke(context, input).await,
        "ListDatabases" | "list_databases" => op_list_databases::invoke(context, input).await,
        "ListTables" | "list_tables" => op_list_tables::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-write"))),
    }
}
