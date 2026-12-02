use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeApplicationAssociations" | "describe_application_associations" | "DescribeApplications" | "describe_applications" | "DescribeBundleAssociations" | "describe_bundle_associations" | "DescribeConnectClientAddIns" | "describe_connect_client_add_ins" | "DescribeConnectionAliases" | "describe_connection_aliases" | "DescribeImageAssociations" | "describe_image_associations" | "DescribeIpGroups" | "describe_ip_groups" | "DescribeWorkspaceAssociations" | "describe_workspace_associations" | "DescribeWorkspaceBundles" | "describe_workspace_bundles" | "DescribeWorkspaceDirectories" | "describe_workspace_directories" | "DescribeWorkspaceImages" | "describe_workspace_images" | "DescribeWorkspaces" | "describe_workspaces" | "DescribeWorkspacesPoolSessions" | "describe_workspaces_pool_sessions" | "DescribeWorkspacesPools" | "describe_workspaces_pools" | "GetAccountLink" | "get_account_link" | "ListAccountLinks" | "list_account_links" | "ListAccountModels" | "list_account_models" | "ListAgenticConnectors" | "list_agentic_connectors" | "ListAgenticContexts" | "list_agentic_contexts" | "ListAgenticPersonaConfigurations" | "list_agentic_persona_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApplicationAssociations" | "describe_application_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_application_associations::invoke(context, input)); future.await }
        "DescribeApplications" | "describe_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_applications::invoke(context, input)); future.await }
        "DescribeBundleAssociations" | "describe_bundle_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_bundle_associations::invoke(context, input)); future.await }
        "DescribeConnectClientAddIns" | "describe_connect_client_add_ins" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connect_client_add_ins::invoke(context, input)); future.await }
        "DescribeConnectionAliases" | "describe_connection_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connection_aliases::invoke(context, input)); future.await }
        "DescribeImageAssociations" | "describe_image_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_image_associations::invoke(context, input)); future.await }
        "DescribeIpGroups" | "describe_ip_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ip_groups::invoke(context, input)); future.await }
        "DescribeWorkspaceAssociations" | "describe_workspace_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspace_associations::invoke(context, input)); future.await }
        "DescribeWorkspaceBundles" | "describe_workspace_bundles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspace_bundles::invoke(context, input)); future.await }
        "DescribeWorkspaceDirectories" | "describe_workspace_directories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspace_directories::invoke(context, input)); future.await }
        "DescribeWorkspaceImages" | "describe_workspace_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspace_images::invoke(context, input)); future.await }
        "DescribeWorkspaces" | "describe_workspaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspaces::invoke(context, input)); future.await }
        "DescribeWorkspacesPoolSessions" | "describe_workspaces_pool_sessions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspaces_pool_sessions::invoke(context, input)); future.await }
        "DescribeWorkspacesPools" | "describe_workspaces_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workspaces_pools::invoke(context, input)); future.await }
        "GetAccountLink" | "get_account_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_account_link::invoke(context, input)); future.await }
        "ListAccountLinks" | "list_account_links" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_links::invoke(context, input)); future.await }
        "ListAccountModels" | "list_account_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_models::invoke(context, input)); future.await }
        "ListAgenticConnectors" | "list_agentic_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agentic_connectors::invoke(context, input)); future.await }
        "ListAgenticContexts" | "list_agentic_contexts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agentic_contexts::invoke(context, input)); future.await }
        "ListAgenticPersonaConfigurations" | "list_agentic_persona_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agentic_persona_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces"))),
    }
}
