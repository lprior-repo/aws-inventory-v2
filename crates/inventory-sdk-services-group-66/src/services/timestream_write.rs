use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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

fn client_without_discovery(context: &Context) -> Result<aws_sdk_timestreamwrite::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_timestreamwrite::Client>("aws_sdk_timestreamwrite", context.max_body_bytes(), || {
        let config = aws_sdk_timestreamwrite::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_timestreamwrite::Client::from_conf(config.build())
    })
}
async fn client(context: &Context) -> Result<aws_sdk_timestreamwrite::Client, SdkServiceError> {
    if context.endpoint_url().is_some() {
        return client_without_discovery(context);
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
    matches!(operation, "DescribeBatchLoadTask" | "describe_batch_load_task" | "DescribeDatabase" | "describe_database" | "DescribeEndpoints" | "describe_endpoints" | "DescribeTable" | "describe_table" | "ListBatchLoadTasks" | "list_batch_load_tasks" | "ListDatabases" | "list_databases" | "ListTables" | "list_tables" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBatchLoadTask" | "describe_batch_load_task" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_batch_load_task::invoke(context, input)); future.await }
        "DescribeDatabase" | "describe_database" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_database::invoke(context, input)); future.await }
        "DescribeEndpoints" | "describe_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoints::invoke(context, input)); future.await }
        "DescribeTable" | "describe_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_table::invoke(context, input)); future.await }
        "ListBatchLoadTasks" | "list_batch_load_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_batch_load_tasks::invoke(context, input)); future.await }
        "ListDatabases" | "list_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_databases::invoke(context, input)); future.await }
        "ListTables" | "list_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tables::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-write"))),
    }
}
