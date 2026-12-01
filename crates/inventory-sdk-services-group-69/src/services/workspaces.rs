use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "workspaces/op_describe_application_associations.rs"]
mod op_describe_application_associations;
#[path = "workspaces/op_describe_applications.rs"]
mod op_describe_applications;
#[path = "workspaces/op_describe_bundle_associations.rs"]
mod op_describe_bundle_associations;
#[path = "workspaces/op_describe_connect_client_add_ins.rs"]
mod op_describe_connect_client_add_ins;
#[path = "workspaces/op_describe_connection_aliases.rs"]
mod op_describe_connection_aliases;
#[path = "workspaces/op_describe_image_associations.rs"]
mod op_describe_image_associations;
#[path = "workspaces/op_describe_ip_groups.rs"]
mod op_describe_ip_groups;
#[path = "workspaces/op_describe_workspace_associations.rs"]
mod op_describe_workspace_associations;
#[path = "workspaces/op_describe_workspace_bundles.rs"]
mod op_describe_workspace_bundles;
#[path = "workspaces/op_describe_workspace_directories.rs"]
mod op_describe_workspace_directories;
#[path = "workspaces/op_describe_workspace_images.rs"]
mod op_describe_workspace_images;
#[path = "workspaces/op_describe_workspaces.rs"]
mod op_describe_workspaces;
#[path = "workspaces/op_describe_workspaces_pool_sessions.rs"]
mod op_describe_workspaces_pool_sessions;
#[path = "workspaces/op_describe_workspaces_pools.rs"]
mod op_describe_workspaces_pools;
#[path = "workspaces/op_get_account_link.rs"]
mod op_get_account_link;
#[path = "workspaces/op_list_account_links.rs"]
mod op_list_account_links;
#[path = "workspaces/op_list_account_models.rs"]
mod op_list_account_models;
#[path = "workspaces/op_list_agentic_connectors.rs"]
mod op_list_agentic_connectors;
#[path = "workspaces/op_list_agentic_contexts.rs"]
mod op_list_agentic_contexts;
#[path = "workspaces/op_list_agentic_persona_configurations.rs"]
mod op_list_agentic_persona_configurations;

fn client(context: &Context) -> Result<aws_sdk_workspaces::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workspaces::Client>("aws_sdk_workspaces", context.max_body_bytes(), || {
        let config = aws_sdk_workspaces::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workspaces::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeApplicationAssociations" | "describe_application_associations" => true,
        "DescribeApplications" | "describe_applications" => true,
        "DescribeBundleAssociations" | "describe_bundle_associations" => true,
        "DescribeConnectClientAddIns" | "describe_connect_client_add_ins" => true,
        "DescribeConnectionAliases" | "describe_connection_aliases" => true,
        "DescribeImageAssociations" | "describe_image_associations" => true,
        "DescribeIpGroups" | "describe_ip_groups" => true,
        "DescribeWorkspaceAssociations" | "describe_workspace_associations" => true,
        "DescribeWorkspaceBundles" | "describe_workspace_bundles" => true,
        "DescribeWorkspaceDirectories" | "describe_workspace_directories" => true,
        "DescribeWorkspaceImages" | "describe_workspace_images" => true,
        "DescribeWorkspaces" | "describe_workspaces" => true,
        "DescribeWorkspacesPoolSessions" | "describe_workspaces_pool_sessions" => true,
        "DescribeWorkspacesPools" | "describe_workspaces_pools" => true,
        "GetAccountLink" | "get_account_link" => true,
        "ListAccountLinks" | "list_account_links" => true,
        "ListAccountModels" | "list_account_models" => true,
        "ListAgenticConnectors" | "list_agentic_connectors" => true,
        "ListAgenticContexts" | "list_agentic_contexts" => true,
        "ListAgenticPersonaConfigurations" | "list_agentic_persona_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApplicationAssociations" | "describe_application_associations" => op_describe_application_associations::invoke(context, input).await,
        "DescribeApplications" | "describe_applications" => op_describe_applications::invoke(context, input).await,
        "DescribeBundleAssociations" | "describe_bundle_associations" => op_describe_bundle_associations::invoke(context, input).await,
        "DescribeConnectClientAddIns" | "describe_connect_client_add_ins" => op_describe_connect_client_add_ins::invoke(context, input).await,
        "DescribeConnectionAliases" | "describe_connection_aliases" => op_describe_connection_aliases::invoke(context, input).await,
        "DescribeImageAssociations" | "describe_image_associations" => op_describe_image_associations::invoke(context, input).await,
        "DescribeIpGroups" | "describe_ip_groups" => op_describe_ip_groups::invoke(context, input).await,
        "DescribeWorkspaceAssociations" | "describe_workspace_associations" => op_describe_workspace_associations::invoke(context, input).await,
        "DescribeWorkspaceBundles" | "describe_workspace_bundles" => op_describe_workspace_bundles::invoke(context, input).await,
        "DescribeWorkspaceDirectories" | "describe_workspace_directories" => op_describe_workspace_directories::invoke(context, input).await,
        "DescribeWorkspaceImages" | "describe_workspace_images" => op_describe_workspace_images::invoke(context, input).await,
        "DescribeWorkspaces" | "describe_workspaces" => op_describe_workspaces::invoke(context, input).await,
        "DescribeWorkspacesPoolSessions" | "describe_workspaces_pool_sessions" => op_describe_workspaces_pool_sessions::invoke(context, input).await,
        "DescribeWorkspacesPools" | "describe_workspaces_pools" => op_describe_workspaces_pools::invoke(context, input).await,
        "GetAccountLink" | "get_account_link" => op_get_account_link::invoke(context, input).await,
        "ListAccountLinks" | "list_account_links" => op_list_account_links::invoke(context, input).await,
        "ListAccountModels" | "list_account_models" => op_list_account_models::invoke(context, input).await,
        "ListAgenticConnectors" | "list_agentic_connectors" => op_list_agentic_connectors::invoke(context, input).await,
        "ListAgenticContexts" | "list_agentic_contexts" => op_list_agentic_contexts::invoke(context, input).await,
        "ListAgenticPersonaConfigurations" | "list_agentic_persona_configurations" => op_list_agentic_persona_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces"))),
    }
}
