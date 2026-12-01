use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "dynamodb/op_describe_backup.rs"]
mod op_describe_backup;
#[path = "dynamodb/op_describe_bulk_operation.rs"]
mod op_describe_bulk_operation;
#[path = "dynamodb/op_describe_global_table.rs"]
mod op_describe_global_table;
#[path = "dynamodb/op_describe_global_table_settings.rs"]
mod op_describe_global_table_settings;
#[path = "dynamodb/op_describe_import.rs"]
mod op_describe_import;
#[path = "dynamodb/op_describe_kinesis_streaming_destination.rs"]
mod op_describe_kinesis_streaming_destination;
#[path = "dynamodb/op_describe_table.rs"]
mod op_describe_table;
#[path = "dynamodb/op_describe_table_replica_auto_scaling.rs"]
mod op_describe_table_replica_auto_scaling;
#[path = "dynamodb/op_list_backups.rs"]
mod op_list_backups;
#[path = "dynamodb/op_list_bulk_operations.rs"]
mod op_list_bulk_operations;
#[path = "dynamodb/op_list_exports.rs"]
mod op_list_exports;
#[path = "dynamodb/op_list_global_tables.rs"]
mod op_list_global_tables;
#[path = "dynamodb/op_list_imports.rs"]
mod op_list_imports;
#[path = "dynamodb/op_list_tables.rs"]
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
    match operation {
        "DescribeBackup" | "describe_backup" => true,
        "DescribeBulkOperation" | "describe_bulk_operation" => true,
        "DescribeGlobalTable" | "describe_global_table" => true,
        "DescribeGlobalTableSettings" | "describe_global_table_settings" => true,
        "DescribeImport" | "describe_import" => true,
        "DescribeKinesisStreamingDestination" | "describe_kinesis_streaming_destination" => true,
        "DescribeTable" | "describe_table" => true,
        "DescribeTableReplicaAutoScaling" | "describe_table_replica_auto_scaling" => true,
        "ListBackups" | "list_backups" => true,
        "ListBulkOperations" | "list_bulk_operations" => true,
        "ListExports" | "list_exports" => true,
        "ListGlobalTables" | "list_global_tables" => true,
        "ListImports" | "list_imports" => true,
        "ListTables" | "list_tables" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackup" | "describe_backup" => op_describe_backup::invoke(context, input).await,
        "DescribeBulkOperation" | "describe_bulk_operation" => op_describe_bulk_operation::invoke(context, input).await,
        "DescribeGlobalTable" | "describe_global_table" => op_describe_global_table::invoke(context, input).await,
        "DescribeGlobalTableSettings" | "describe_global_table_settings" => op_describe_global_table_settings::invoke(context, input).await,
        "DescribeImport" | "describe_import" => op_describe_import::invoke(context, input).await,
        "DescribeKinesisStreamingDestination" | "describe_kinesis_streaming_destination" => op_describe_kinesis_streaming_destination::invoke(context, input).await,
        "DescribeTable" | "describe_table" => op_describe_table::invoke(context, input).await,
        "DescribeTableReplicaAutoScaling" | "describe_table_replica_auto_scaling" => op_describe_table_replica_auto_scaling::invoke(context, input).await,
        "ListBackups" | "list_backups" => op_list_backups::invoke(context, input).await,
        "ListBulkOperations" | "list_bulk_operations" => op_list_bulk_operations::invoke(context, input).await,
        "ListExports" | "list_exports" => op_list_exports::invoke(context, input).await,
        "ListGlobalTables" | "list_global_tables" => op_list_global_tables::invoke(context, input).await,
        "ListImports" | "list_imports" => op_list_imports::invoke(context, input).await,
        "ListTables" | "list_tables" => op_list_tables::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dynamodb"))),
    }
}
