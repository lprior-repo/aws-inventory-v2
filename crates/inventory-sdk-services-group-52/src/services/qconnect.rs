use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListAIPromptVersions" | "list_ai_prompt_versions" => true,
        "ListAIPrompts" | "list_ai_prompts" => true,
        "ListAssistantAssociations" | "list_assistant_associations" => true,
        "ListAssistants" | "list_assistants" => true,
        "ListKnowledgeBases" | "list_knowledge_bases" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAIPromptVersions" | "list_ai_prompt_versions" => op_list_ai_prompt_versions::invoke(context, input).await,
        "ListAIPrompts" | "list_ai_prompts" => op_list_ai_prompts::invoke(context, input).await,
        "ListAssistantAssociations" | "list_assistant_associations" => op_list_assistant_associations::invoke(context, input).await,
        "ListAssistants" | "list_assistants" => op_list_assistants::invoke(context, input).await,
        "ListKnowledgeBases" | "list_knowledge_bases" => op_list_knowledge_bases::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qconnect"))),
    }
}
