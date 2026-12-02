use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "qconnect/op_create_ai_prompt.rs"]
mod op_create_ai_prompt;
#[path = "qconnect/op_create_assistant.rs"]
mod op_create_assistant;
#[path = "qconnect/op_create_assistant_association.rs"]
mod op_create_assistant_association;
#[path = "qconnect/op_create_knowledge_base.rs"]
mod op_create_knowledge_base;

fn client(context: &Context) -> Result<aws_sdk_qconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_qconnect::Client>("aws_sdk_qconnect", context.max_body_bytes(), || {
        let config = aws_sdk_qconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_qconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAIPrompt" | "create_ai_prompt" | "CreateAssistant" | "create_assistant" | "CreateAssistantAssociation" | "create_assistant_association" | "CreateKnowledgeBase" | "create_knowledge_base")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAIPrompt" | "create_ai_prompt" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ai_prompt::invoke(context, input)); future.await }
        "CreateAssistant" | "create_assistant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_assistant::invoke(context, input)); future.await }
        "CreateAssistantAssociation" | "create_assistant_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_assistant_association::invoke(context, input)); future.await }
        "CreateKnowledgeBase" | "create_knowledge_base" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_knowledge_base::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qconnect"))),
    }
}
