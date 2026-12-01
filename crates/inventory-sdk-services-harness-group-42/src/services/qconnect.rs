use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateAIPrompt" | "create_ai_prompt" => true,
        "CreateAssistant" | "create_assistant" => true,
        "CreateAssistantAssociation" | "create_assistant_association" => true,
        "CreateKnowledgeBase" | "create_knowledge_base" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAIPrompt" | "create_ai_prompt" => op_create_ai_prompt::invoke(context, input).await,
        "CreateAssistant" | "create_assistant" => op_create_assistant::invoke(context, input).await,
        "CreateAssistantAssociation" | "create_assistant_association" => op_create_assistant_association::invoke(context, input).await,
        "CreateKnowledgeBase" | "create_knowledge_base" => op_create_knowledge_base::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qconnect"))),
    }
}
