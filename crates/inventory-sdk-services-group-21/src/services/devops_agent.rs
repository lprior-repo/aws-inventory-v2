use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "devops_agent/op_list_agent_spaces.rs"]
mod op_list_agent_spaces;
#[path = "devops_agent/op_list_asset_files.rs"]
mod op_list_asset_files;
#[path = "devops_agent/op_list_asset_versions.rs"]
mod op_list_asset_versions;
#[path = "devops_agent/op_list_assets.rs"]
mod op_list_assets;
#[path = "devops_agent/op_list_associations.rs"]
mod op_list_associations;
#[path = "devops_agent/op_list_backlog_tasks.rs"]
mod op_list_backlog_tasks;
#[path = "devops_agent/op_list_goals.rs"]
mod op_list_goals;
#[path = "devops_agent/op_list_private_connections.rs"]
mod op_list_private_connections;
#[path = "devops_agent/op_list_services.rs"]
mod op_list_services;
#[path = "devops_agent/op_list_triggers.rs"]
mod op_list_triggers;

fn client(context: &Context) -> Result<aws_sdk_devopsagent::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_devopsagent::Client>("aws_sdk_devopsagent", context.max_body_bytes(), || {
        let config = aws_sdk_devopsagent::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_devopsagent::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAgentSpaces" | "list_agent_spaces" => true,
        "ListAssetFiles" | "list_asset_files" => true,
        "ListAssetVersions" | "list_asset_versions" => true,
        "ListAssets" | "list_assets" => true,
        "ListAssociations" | "list_associations" => true,
        "ListBacklogTasks" | "list_backlog_tasks" => true,
        "ListGoals" | "list_goals" => true,
        "ListPrivateConnections" | "list_private_connections" => true,
        "ListServices" | "list_services" => true,
        "ListTriggers" | "list_triggers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAgentSpaces" | "list_agent_spaces" => op_list_agent_spaces::invoke(context, input).await,
        "ListAssetFiles" | "list_asset_files" => op_list_asset_files::invoke(context, input).await,
        "ListAssetVersions" | "list_asset_versions" => op_list_asset_versions::invoke(context, input).await,
        "ListAssets" | "list_assets" => op_list_assets::invoke(context, input).await,
        "ListAssociations" | "list_associations" => op_list_associations::invoke(context, input).await,
        "ListBacklogTasks" | "list_backlog_tasks" => op_list_backlog_tasks::invoke(context, input).await,
        "ListGoals" | "list_goals" => op_list_goals::invoke(context, input).await,
        "ListPrivateConnections" | "list_private_connections" => op_list_private_connections::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        "ListTriggers" | "list_triggers" => op_list_triggers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "devops-agent"))),
    }
}
