use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_assistant;
mod op_get_assistant_association;
mod op_get_knowledge_base;
mod op_list_assistant_associations;
mod op_list_assistants;
mod op_list_import_jobs;
mod op_list_knowledge_bases;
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
    matches!(operation, "GetAssistant" | "get_assistant" | "GetAssistantAssociation" | "get_assistant_association" | "GetKnowledgeBase" | "get_knowledge_base" | "ListAssistantAssociations" | "list_assistant_associations" | "ListAssistants" | "list_assistants" | "ListImportJobs" | "list_import_jobs" | "ListKnowledgeBases" | "list_knowledge_bases" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAssistant" | "get_assistant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_assistant::invoke(context, input)); future.await }
        "GetAssistantAssociation" | "get_assistant_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_assistant_association::invoke(context, input)); future.await }
        "GetKnowledgeBase" | "get_knowledge_base" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_knowledge_base::invoke(context, input)); future.await }
        "ListAssistantAssociations" | "list_assistant_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assistant_associations::invoke(context, input)); future.await }
        "ListAssistants" | "list_assistants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assistants::invoke(context, input)); future.await }
        "ListImportJobs" | "list_import_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_import_jobs::invoke(context, input)); future.await }
        "ListKnowledgeBases" | "list_knowledge_bases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_knowledge_bases::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wisdom"))),
    }
}
