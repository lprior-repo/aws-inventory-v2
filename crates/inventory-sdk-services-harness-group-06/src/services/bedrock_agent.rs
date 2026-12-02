use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bedrock_agent/op_create_knowledge_base.rs"]
mod op_create_knowledge_base;

fn client(context: &Context) -> Result<aws_sdk_bedrockagent::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockagent::Client>("aws_sdk_bedrockagent", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockagent::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockagent::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateKnowledgeBase" | "create_knowledge_base")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateKnowledgeBase" | "create_knowledge_base" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_knowledge_base::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agent"))),
    }
}
