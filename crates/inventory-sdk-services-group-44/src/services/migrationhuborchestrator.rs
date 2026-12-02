use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "migrationhuborchestrator/op_list_workflows.rs"]
mod op_list_workflows;

fn client(context: &Context) -> Result<aws_sdk_migrationhuborchestrator::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhuborchestrator::Client>("aws_sdk_migrationhuborchestrator", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhuborchestrator::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhuborchestrator::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListWorkflows" | "list_workflows")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListWorkflows" | "list_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflows::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhuborchestrator"))),
    }
}
