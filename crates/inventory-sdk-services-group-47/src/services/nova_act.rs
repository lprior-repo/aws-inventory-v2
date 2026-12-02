use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "nova_act/op_list_workflow_definitions.rs"]
mod op_list_workflow_definitions;

fn client(context: &Context) -> Result<aws_sdk_novaact::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_novaact::Client>("aws_sdk_novaact", context.max_body_bytes(), || {
        let config = aws_sdk_novaact::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_novaact::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListWorkflowDefinitions" | "list_workflow_definitions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListWorkflowDefinitions" | "list_workflow_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflow_definitions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "nova-act"))),
    }
}
