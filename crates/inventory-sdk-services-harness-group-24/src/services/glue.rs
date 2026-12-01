use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "glue/op_create_crawler.rs"]
mod op_create_crawler;
#[path = "glue/op_create_database.rs"]
mod op_create_database;
#[path = "glue/op_create_job.rs"]
mod op_create_job;
#[path = "glue/op_create_table.rs"]
mod op_create_table;

fn client(context: &Context) -> Result<aws_sdk_glue::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_glue::Client>("aws_sdk_glue", context.max_body_bytes(), || {
        let config = aws_sdk_glue::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_glue::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateCrawler" | "create_crawler" => true,
        "CreateDatabase" | "create_database" => true,
        "CreateJob" | "create_job" => true,
        "CreateTable" | "create_table" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCrawler" | "create_crawler" => op_create_crawler::invoke(context, input).await,
        "CreateDatabase" | "create_database" => op_create_database::invoke(context, input).await,
        "CreateJob" | "create_job" => op_create_job::invoke(context, input).await,
        "CreateTable" | "create_table" => op_create_table::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "glue"))),
    }
}
