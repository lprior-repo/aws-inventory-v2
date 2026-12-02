use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bedrock_agentcore_control/op_create_workload_identity.rs"]
mod op_create_workload_identity;

fn client(context: &Context) -> Result<aws_sdk_bedrockagentcorecontrol::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockagentcorecontrol::Client>("aws_sdk_bedrockagentcorecontrol", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockagentcorecontrol::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockagentcorecontrol::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateWorkloadIdentity" | "create_workload_identity")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateWorkloadIdentity" | "create_workload_identity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_workload_identity::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agentcore-control"))),
    }
}
