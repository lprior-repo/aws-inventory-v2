use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "s3tables/op_list_namespaces.rs"]
mod op_list_namespaces;
#[path = "s3tables/op_list_table_buckets.rs"]
mod op_list_table_buckets;
#[path = "s3tables/op_list_table_migrations.rs"]
mod op_list_table_migrations;
#[path = "s3tables/op_list_tables.rs"]
mod op_list_tables;
#[path = "s3tables/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_s3tables::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3tables::Client>("aws_sdk_s3tables", context.max_body_bytes(), || {
        let config = aws_sdk_s3tables::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3tables::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListNamespaces" | "list_namespaces" => true,
        "ListTableBuckets" | "list_table_buckets" => true,
        "ListTableMigrations" | "list_table_migrations" => true,
        "ListTables" | "list_tables" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListNamespaces" | "list_namespaces" => op_list_namespaces::invoke(context, input).await,
        "ListTableBuckets" | "list_table_buckets" => op_list_table_buckets::invoke(context, input).await,
        "ListTableMigrations" | "list_table_migrations" => op_list_table_migrations::invoke(context, input).await,
        "ListTables" | "list_tables" => op_list_tables::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3tables"))),
    }
}
