use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateCrawler" | "create_crawler" | "CreateDatabase" | "create_database" | "CreateJob" | "create_job" | "CreateTable" | "create_table")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCrawler" | "create_crawler" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_crawler::invoke(context, input)); future.await }
        "CreateDatabase" | "create_database" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_database::invoke(context, input)); future.await }
        "CreateJob" | "create_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_job::invoke(context, input)); future.await }
        "CreateTable" | "create_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_table::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "glue"))),
    }
}
