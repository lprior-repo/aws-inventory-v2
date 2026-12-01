use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "clouddirectory/op_list_development_schema_arns.rs"]
mod op_list_development_schema_arns;
#[path = "clouddirectory/op_list_directories.rs"]
mod op_list_directories;
#[path = "clouddirectory/op_list_published_schema_arns.rs"]
mod op_list_published_schema_arns;

fn client(context: &Context) -> Result<aws_sdk_clouddirectory::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_clouddirectory::Client>("aws_sdk_clouddirectory", context.max_body_bytes(), || {
        let config = aws_sdk_clouddirectory::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_clouddirectory::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDevelopmentSchemaArns" | "list_development_schema_arns" => true,
        "ListDirectories" | "list_directories" => true,
        "ListPublishedSchemaArns" | "list_published_schema_arns" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDevelopmentSchemaArns" | "list_development_schema_arns" => op_list_development_schema_arns::invoke(context, input).await,
        "ListDirectories" | "list_directories" => op_list_directories::invoke(context, input).await,
        "ListPublishedSchemaArns" | "list_published_schema_arns" => op_list_published_schema_arns::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "clouddirectory"))),
    }
}
