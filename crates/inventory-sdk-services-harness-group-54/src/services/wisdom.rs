use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "wisdom/op_create_assistant.rs"]
mod op_create_assistant;
#[path = "wisdom/op_create_assistant_association.rs"]
mod op_create_assistant_association;
#[path = "wisdom/op_create_content.rs"]
mod op_create_content;
#[path = "wisdom/op_create_knowledge_base.rs"]
mod op_create_knowledge_base;
#[path = "wisdom/op_create_quick_response.rs"]
mod op_create_quick_response;
#[path = "wisdom/op_start_content_upload.rs"]
mod op_start_content_upload;

fn client(context: &Context) -> Result<aws_sdk_wisdom::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wisdom::Client>("aws_sdk_wisdom", context.max_body_bytes(), || {
        let config = aws_sdk_wisdom::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wisdom::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAssistant" | "create_assistant" => true,
        "CreateAssistantAssociation" | "create_assistant_association" => true,
        "CreateContent" | "create_content" => true,
        "CreateKnowledgeBase" | "create_knowledge_base" => true,
        "CreateQuickResponse" | "create_quick_response" => true,
        "StartContentUpload" | "start_content_upload" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAssistant" | "create_assistant" => op_create_assistant::invoke(context, input).await,
        "CreateAssistantAssociation" | "create_assistant_association" => op_create_assistant_association::invoke(context, input).await,
        "CreateContent" | "create_content" => op_create_content::invoke(context, input).await,
        "CreateKnowledgeBase" | "create_knowledge_base" => op_create_knowledge_base::invoke(context, input).await,
        "CreateQuickResponse" | "create_quick_response" => op_create_quick_response::invoke(context, input).await,
        "StartContentUpload" | "start_content_upload" => op_start_content_upload::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wisdom"))),
    }
}
