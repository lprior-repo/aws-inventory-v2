use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "aiops/op_create_investigation_group.rs"]
mod op_create_investigation_group;

fn client(context: &Context) -> Result<aws_sdk_aiops::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_aiops::Client>("aws_sdk_aiops", context.max_body_bytes(), || {
        let config = aws_sdk_aiops::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_aiops::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateInvestigationGroup" | "create_investigation_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateInvestigationGroup" | "create_investigation_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_investigation_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "aiops"))),
    }
}
