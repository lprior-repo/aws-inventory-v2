use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "s3tables/op_create_namespace.rs"]
mod op_create_namespace;
#[path = "s3tables/op_create_table.rs"]
mod op_create_table;
#[path = "s3tables/op_create_table_bucket.rs"]
mod op_create_table_bucket;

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
    matches!(operation, "CreateNamespace" | "create_namespace" | "CreateTable" | "create_table" | "CreateTableBucket" | "create_table_bucket")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateNamespace" | "create_namespace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_namespace::invoke(context, input)); future.await }
        "CreateTable" | "create_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_table::invoke(context, input)); future.await }
        "CreateTableBucket" | "create_table_bucket" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_table_bucket::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3tables"))),
    }
}
