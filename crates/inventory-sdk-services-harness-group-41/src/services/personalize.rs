use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "personalize/op_create_dataset_group.rs"]
mod op_create_dataset_group;
#[path = "personalize/op_create_filter.rs"]
mod op_create_filter;
#[path = "personalize/op_create_schema.rs"]
mod op_create_schema;

fn client(context: &Context) -> Result<aws_sdk_personalize::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_personalize::Client>("aws_sdk_personalize", context.max_body_bytes(), || {
        let config = aws_sdk_personalize::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_personalize::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDatasetGroup" | "create_dataset_group" => true,
        "CreateFilter" | "create_filter" => true,
        "CreateSchema" | "create_schema" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDatasetGroup" | "create_dataset_group" => op_create_dataset_group::invoke(context, input).await,
        "CreateFilter" | "create_filter" => op_create_filter::invoke(context, input).await,
        "CreateSchema" | "create_schema" => op_create_schema::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "personalize"))),
    }
}
