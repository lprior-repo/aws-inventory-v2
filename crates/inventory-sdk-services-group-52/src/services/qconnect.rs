use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "qconnect/op_list_ai_prompt_versions.rs"]
mod op_list_ai_prompt_versions;
#[path = "qconnect/op_list_ai_prompts.rs"]
mod op_list_ai_prompts;
#[path = "qconnect/op_list_assistant_associations.rs"]
mod op_list_assistant_associations;
#[path = "qconnect/op_list_assistants.rs"]
mod op_list_assistants;
#[path = "qconnect/op_list_knowledge_bases.rs"]
mod op_list_knowledge_bases;
#[path = "qconnect/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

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
    matches!(operation, "ListAIPromptVersions" | "list_ai_prompt_versions" | "ListAIPrompts" | "list_ai_prompts" | "ListAssistantAssociations" | "list_assistant_associations" | "ListAssistants" | "list_assistants" | "ListKnowledgeBases" | "list_knowledge_bases" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAIPromptVersions" | "list_ai_prompt_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ai_prompt_versions::invoke(context, input)); future.await }
        "ListAIPrompts" | "list_ai_prompts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ai_prompts::invoke(context, input)); future.await }
        "ListAssistantAssociations" | "list_assistant_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assistant_associations::invoke(context, input)); future.await }
        "ListAssistants" | "list_assistants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assistants::invoke(context, input)); future.await }
        "ListKnowledgeBases" | "list_knowledge_bases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_knowledge_bases::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qconnect"))),
    }
}
