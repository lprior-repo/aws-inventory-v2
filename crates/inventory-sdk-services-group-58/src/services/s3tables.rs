use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListNamespaces" | "list_namespaces" | "ListTableBuckets" | "list_table_buckets" | "ListTableMigrations" | "list_table_migrations" | "ListTables" | "list_tables" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListNamespaces" | "list_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_namespaces::invoke(context, input)); future.await }
        "ListTableBuckets" | "list_table_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_table_buckets::invoke(context, input)); future.await }
        "ListTableMigrations" | "list_table_migrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_table_migrations::invoke(context, input)); future.await }
        "ListTables" | "list_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tables::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3tables"))),
    }
}
