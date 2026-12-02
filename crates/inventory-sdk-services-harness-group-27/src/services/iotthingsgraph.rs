use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iotthingsgraph/op_create_flow_template.rs"]
mod op_create_flow_template;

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
    matches!(operation, "CreateFlowTemplate" | "create_flow_template")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateFlowTemplate" | "create_flow_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_flow_template::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotthingsgraph"))),
    }
}
