use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateAssistant" | "create_assistant" | "CreateAssistantAssociation" | "create_assistant_association" | "CreateContent" | "create_content" | "CreateKnowledgeBase" | "create_knowledge_base" | "CreateQuickResponse" | "create_quick_response" | "StartContentUpload" | "start_content_upload")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAssistant" | "create_assistant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_assistant::invoke(context, input)); future.await }
        "CreateAssistantAssociation" | "create_assistant_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_assistant_association::invoke(context, input)); future.await }
        "CreateContent" | "create_content" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_content::invoke(context, input)); future.await }
        "CreateKnowledgeBase" | "create_knowledge_base" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_knowledge_base::invoke(context, input)); future.await }
        "CreateQuickResponse" | "create_quick_response" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_quick_response::invoke(context, input)); future.await }
        "StartContentUpload" | "start_content_upload" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_content_upload::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wisdom"))),
    }
}
