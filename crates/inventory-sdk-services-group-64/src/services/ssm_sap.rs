use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ssm_sap/op_list_applications.rs"]
mod op_list_applications;
#[path = "ssm_sap/op_list_components.rs"]
mod op_list_components;
#[path = "ssm_sap/op_list_databases.rs"]
mod op_list_databases;
#[path = "ssm_sap/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_ssmsap::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssmsap::Client>("aws_sdk_ssmsap", context.max_body_bytes(), || {
        let config = aws_sdk_ssmsap::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssmsap::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListApplications" | "list_applications" => true,
        "ListComponents" | "list_components" => true,
        "ListDatabases" | "list_databases" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListComponents" | "list_components" => op_list_components::invoke(context, input).await,
        "ListDatabases" | "list_databases" => op_list_databases::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-sap"))),
    }
}
