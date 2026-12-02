use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "wellarchitected/op_list_agent_goals.rs"]
mod op_list_agent_goals;
#[path = "wellarchitected/op_list_agent_profiles.rs"]
mod op_list_agent_profiles;
#[path = "wellarchitected/op_list_lenses.rs"]
mod op_list_lenses;
#[path = "wellarchitected/op_list_profiles.rs"]
mod op_list_profiles;
#[path = "wellarchitected/op_list_review_templates.rs"]
mod op_list_review_templates;
#[path = "wellarchitected/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "wellarchitected/op_list_workloads.rs"]
mod op_list_workloads;

fn client(context: &Context) -> Result<aws_sdk_wellarchitected::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wellarchitected::Client>("aws_sdk_wellarchitected", context.max_body_bytes(), || {
        let config = aws_sdk_wellarchitected::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wellarchitected::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAgentGoals" | "list_agent_goals" | "ListAgentProfiles" | "list_agent_profiles" | "ListLenses" | "list_lenses" | "ListProfiles" | "list_profiles" | "ListReviewTemplates" | "list_review_templates" | "ListTagsForResource" | "list_tags_for_resource" | "ListWorkloads" | "list_workloads")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAgentGoals" | "list_agent_goals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_goals::invoke(context, input)); future.await }
        "ListAgentProfiles" | "list_agent_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_profiles::invoke(context, input)); future.await }
        "ListLenses" | "list_lenses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lenses::invoke(context, input)); future.await }
        "ListProfiles" | "list_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiles::invoke(context, input)); future.await }
        "ListReviewTemplates" | "list_review_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_review_templates::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListWorkloads" | "list_workloads" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workloads::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wellarchitected"))),
    }
}
