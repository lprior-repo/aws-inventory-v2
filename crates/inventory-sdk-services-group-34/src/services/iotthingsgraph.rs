use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iotthingsgraph/op_search_flow_templates.rs"]
mod op_search_flow_templates;
#[path = "iotthingsgraph/op_search_system_instances.rs"]
mod op_search_system_instances;
#[path = "iotthingsgraph/op_search_system_templates.rs"]
mod op_search_system_templates;

fn client(context: &Context) -> Result<aws_sdk_iotthingsgraph::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotthingsgraph::Client>("aws_sdk_iotthingsgraph", context.max_body_bytes(), || {
        let config = aws_sdk_iotthingsgraph::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotthingsgraph::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "SearchFlowTemplates" | "search_flow_templates" | "SearchSystemInstances" | "search_system_instances" | "SearchSystemTemplates" | "search_system_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "SearchFlowTemplates" | "search_flow_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_search_flow_templates::invoke(context, input)); future.await }
        "SearchSystemInstances" | "search_system_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_search_system_instances::invoke(context, input)); future.await }
        "SearchSystemTemplates" | "search_system_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_search_system_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotthingsgraph"))),
    }
}
