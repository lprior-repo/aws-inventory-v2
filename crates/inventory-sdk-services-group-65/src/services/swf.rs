use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "swf/op_list_activity_types.rs"]
mod op_list_activity_types;
#[path = "swf/op_list_domains.rs"]
mod op_list_domains;
#[path = "swf/op_list_workflow_types.rs"]
mod op_list_workflow_types;

fn client(context: &Context) -> Result<aws_sdk_swf::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_swf::Client>("aws_sdk_swf", context.max_body_bytes(), || {
        let config = aws_sdk_swf::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_swf::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListActivityTypes" | "list_activity_types" => true,
        "ListDomains" | "list_domains" => true,
        "ListWorkflowTypes" | "list_workflow_types" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListActivityTypes" | "list_activity_types" => op_list_activity_types::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListWorkflowTypes" | "list_workflow_types" => op_list_workflow_types::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "swf"))),
    }
}
