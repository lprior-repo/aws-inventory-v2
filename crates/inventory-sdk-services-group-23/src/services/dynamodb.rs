use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_backup;
mod op_describe_bulk_operation;
mod op_describe_global_table;
mod op_describe_global_table_settings;
mod op_describe_import;
mod op_describe_kinesis_streaming_destination;
mod op_describe_table;
mod op_describe_table_replica_auto_scaling;
mod op_list_backups;
mod op_list_bulk_operations;
mod op_list_exports;
mod op_list_global_tables;
mod op_list_imports;
mod op_list_tables;

fn client(context: &Context) -> Result<aws_sdk_dynamodb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dynamodb::Client>("aws_sdk_dynamodb", context.max_body_bytes(), || {
        let config = aws_sdk_dynamodb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dynamodb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeBackup" | "describe_backup" | "DescribeBulkOperation" | "describe_bulk_operation" | "DescribeGlobalTable" | "describe_global_table" | "DescribeGlobalTableSettings" | "describe_global_table_settings" | "DescribeImport" | "describe_import" | "DescribeKinesisStreamingDestination" | "describe_kinesis_streaming_destination" | "DescribeTable" | "describe_table" | "DescribeTableReplicaAutoScaling" | "describe_table_replica_auto_scaling" | "ListBackups" | "list_backups" | "ListBulkOperations" | "list_bulk_operations" | "ListExports" | "list_exports" | "ListGlobalTables" | "list_global_tables" | "ListImports" | "list_imports" | "ListTables" | "list_tables")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackup" | "describe_backup" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_backup::invoke(context, input)); future.await }
        "DescribeBulkOperation" | "describe_bulk_operation" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_bulk_operation::invoke(context, input)); future.await }
        "DescribeGlobalTable" | "describe_global_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_table::invoke(context, input)); future.await }
        "DescribeGlobalTableSettings" | "describe_global_table_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_table_settings::invoke(context, input)); future.await }
        "DescribeImport" | "describe_import" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_import::invoke(context, input)); future.await }
        "DescribeKinesisStreamingDestination" | "describe_kinesis_streaming_destination" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_kinesis_streaming_destination::invoke(context, input)); future.await }
        "DescribeTable" | "describe_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_table::invoke(context, input)); future.await }
        "DescribeTableReplicaAutoScaling" | "describe_table_replica_auto_scaling" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_table_replica_auto_scaling::invoke(context, input)); future.await }
        "ListBackups" | "list_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backups::invoke(context, input)); future.await }
        "ListBulkOperations" | "list_bulk_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bulk_operations::invoke(context, input)); future.await }
        "ListExports" | "list_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_exports::invoke(context, input)); future.await }
        "ListGlobalTables" | "list_global_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_global_tables::invoke(context, input)); future.await }
        "ListImports" | "list_imports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_imports::invoke(context, input)); future.await }
        "ListTables" | "list_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tables::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dynamodb"))),
    }
}
