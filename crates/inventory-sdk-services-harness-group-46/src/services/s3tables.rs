use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateNamespace" | "create_namespace" => true,
        "CreateTable" | "create_table" => true,
        "CreateTableBucket" | "create_table_bucket" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateNamespace" | "create_namespace" => op_create_namespace::invoke(context, input).await,
        "CreateTable" | "create_table" => op_create_table::invoke(context, input).await,
        "CreateTableBucket" | "create_table_bucket" => op_create_table_bucket::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3tables"))),
    }
}
