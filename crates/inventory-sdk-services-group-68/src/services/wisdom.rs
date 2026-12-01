use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "wisdom/op_get_assistant.rs"]
mod op_get_assistant;
#[path = "wisdom/op_get_assistant_association.rs"]
mod op_get_assistant_association;
#[path = "wisdom/op_get_knowledge_base.rs"]
mod op_get_knowledge_base;
#[path = "wisdom/op_list_assistant_associations.rs"]
mod op_list_assistant_associations;
#[path = "wisdom/op_list_assistants.rs"]
mod op_list_assistants;
#[path = "wisdom/op_list_import_jobs.rs"]
mod op_list_import_jobs;
#[path = "wisdom/op_list_knowledge_bases.rs"]
mod op_list_knowledge_bases;
#[path = "wisdom/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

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
        "GetAssistant" | "get_assistant" => true,
        "GetAssistantAssociation" | "get_assistant_association" => true,
        "GetKnowledgeBase" | "get_knowledge_base" => true,
        "ListAssistantAssociations" | "list_assistant_associations" => true,
        "ListAssistants" | "list_assistants" => true,
        "ListImportJobs" | "list_import_jobs" => true,
        "ListKnowledgeBases" | "list_knowledge_bases" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAssistant" | "get_assistant" => op_get_assistant::invoke(context, input).await,
        "GetAssistantAssociation" | "get_assistant_association" => op_get_assistant_association::invoke(context, input).await,
        "GetKnowledgeBase" | "get_knowledge_base" => op_get_knowledge_base::invoke(context, input).await,
        "ListAssistantAssociations" | "list_assistant_associations" => op_list_assistant_associations::invoke(context, input).await,
        "ListAssistants" | "list_assistants" => op_list_assistants::invoke(context, input).await,
        "ListImportJobs" | "list_import_jobs" => op_list_import_jobs::invoke(context, input).await,
        "ListKnowledgeBases" | "list_knowledge_bases" => op_list_knowledge_bases::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wisdom"))),
    }
}
