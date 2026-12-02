use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListApplications" | "list_applications" | "ListComponents" | "list_components" | "ListDatabases" | "list_databases" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListComponents" | "list_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_components::invoke(context, input)); future.await }
        "ListDatabases" | "list_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_databases::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-sap"))),
    }
}
