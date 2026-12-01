use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListAgentGoals" | "list_agent_goals" => true,
        "ListAgentProfiles" | "list_agent_profiles" => true,
        "ListLenses" | "list_lenses" => true,
        "ListProfiles" | "list_profiles" => true,
        "ListReviewTemplates" | "list_review_templates" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListWorkloads" | "list_workloads" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAgentGoals" | "list_agent_goals" => op_list_agent_goals::invoke(context, input).await,
        "ListAgentProfiles" | "list_agent_profiles" => op_list_agent_profiles::invoke(context, input).await,
        "ListLenses" | "list_lenses" => op_list_lenses::invoke(context, input).await,
        "ListProfiles" | "list_profiles" => op_list_profiles::invoke(context, input).await,
        "ListReviewTemplates" | "list_review_templates" => op_list_review_templates::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListWorkloads" | "list_workloads" => op_list_workloads::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wellarchitected"))),
    }
}
