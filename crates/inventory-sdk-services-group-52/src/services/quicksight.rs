use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "quicksight/op_list_action_connectors.rs"]
mod op_list_action_connectors;
#[path = "quicksight/op_list_agents.rs"]
mod op_list_agents;
#[path = "quicksight/op_list_analyses.rs"]
mod op_list_analyses;
#[path = "quicksight/op_list_approval_policies.rs"]
mod op_list_approval_policies;
#[path = "quicksight/op_list_apps.rs"]
mod op_list_apps;
#[path = "quicksight/op_list_brands.rs"]
mod op_list_brands;
#[path = "quicksight/op_list_custom_permissions.rs"]
mod op_list_custom_permissions;
#[path = "quicksight/op_list_dashboards.rs"]
mod op_list_dashboards;
#[path = "quicksight/op_list_data_sets.rs"]
mod op_list_data_sets;
#[path = "quicksight/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "quicksight/op_list_dlp_settings.rs"]
mod op_list_dlp_settings;
#[path = "quicksight/op_list_flows.rs"]
mod op_list_flows;
#[path = "quicksight/op_list_folders.rs"]
mod op_list_folders;
#[path = "quicksight/op_list_groups.rs"]
mod op_list_groups;
#[path = "quicksight/op_list_limits_profiles.rs"]
mod op_list_limits_profiles;
#[path = "quicksight/op_list_namespaces.rs"]
mod op_list_namespaces;
#[path = "quicksight/op_list_o_auth_client_applications.rs"]
mod op_list_o_auth_client_applications;
#[path = "quicksight/op_list_refresh_schedules.rs"]
mod op_list_refresh_schedules;
#[path = "quicksight/op_list_spaces.rs"]
mod op_list_spaces;
#[path = "quicksight/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "quicksight/op_list_templates.rs"]
mod op_list_templates;
#[path = "quicksight/op_list_themes.rs"]
mod op_list_themes;
#[path = "quicksight/op_list_topics.rs"]
mod op_list_topics;
#[path = "quicksight/op_list_topics_v2.rs"]
mod op_list_topics_v2;
#[path = "quicksight/op_list_vpc_connections.rs"]
mod op_list_vpc_connections;

fn client(context: &Context) -> Result<aws_sdk_quicksight::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_quicksight::Client>("aws_sdk_quicksight", context.max_body_bytes(), || {
        let config = aws_sdk_quicksight::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_quicksight::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListActionConnectors" | "list_action_connectors" | "ListAgents" | "list_agents" | "ListAnalyses" | "list_analyses" | "ListApprovalPolicies" | "list_approval_policies" | "ListApps" | "list_apps" | "ListBrands" | "list_brands" | "ListCustomPermissions" | "list_custom_permissions" | "ListDashboards" | "list_dashboards" | "ListDataSets" | "list_data_sets" | "ListDataSources" | "list_data_sources" | "ListDlpSettings" | "list_dlp_settings" | "ListFlows" | "list_flows" | "ListFolders" | "list_folders" | "ListGroups" | "list_groups" | "ListLimitsProfiles" | "list_limits_profiles" | "ListNamespaces" | "list_namespaces" | "ListOAuthClientApplications" | "list_o_auth_client_applications" | "ListRefreshSchedules" | "list_refresh_schedules" | "ListSpaces" | "list_spaces" | "ListTagsForResource" | "list_tags_for_resource" | "ListTemplates" | "list_templates" | "ListThemes" | "list_themes" | "ListTopics" | "list_topics" | "ListTopicsV2" | "list_topics_v2" | "ListVPCConnections" | "list_vpc_connections")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListActionConnectors" | "list_action_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_action_connectors::invoke(context, input)); future.await }
        "ListAgents" | "list_agents" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agents::invoke(context, input)); future.await }
        "ListAnalyses" | "list_analyses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_analyses::invoke(context, input)); future.await }
        "ListApprovalPolicies" | "list_approval_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_approval_policies::invoke(context, input)); future.await }
        "ListApps" | "list_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apps::invoke(context, input)); future.await }
        "ListBrands" | "list_brands" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_brands::invoke(context, input)); future.await }
        "ListCustomPermissions" | "list_custom_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_permissions::invoke(context, input)); future.await }
        "ListDashboards" | "list_dashboards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dashboards::invoke(context, input)); future.await }
        "ListDataSets" | "list_data_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sets::invoke(context, input)); future.await }
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListDlpSettings" | "list_dlp_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dlp_settings::invoke(context, input)); future.await }
        "ListFlows" | "list_flows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flows::invoke(context, input)); future.await }
        "ListFolders" | "list_folders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_folders::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListLimitsProfiles" | "list_limits_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_limits_profiles::invoke(context, input)); future.await }
        "ListNamespaces" | "list_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_namespaces::invoke(context, input)); future.await }
        "ListOAuthClientApplications" | "list_o_auth_client_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_o_auth_client_applications::invoke(context, input)); future.await }
        "ListRefreshSchedules" | "list_refresh_schedules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_refresh_schedules::invoke(context, input)); future.await }
        "ListSpaces" | "list_spaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_spaces::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTemplates" | "list_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_templates::invoke(context, input)); future.await }
        "ListThemes" | "list_themes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_themes::invoke(context, input)); future.await }
        "ListTopics" | "list_topics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topics::invoke(context, input)); future.await }
        "ListTopicsV2" | "list_topics_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topics_v2::invoke(context, input)); future.await }
        "ListVPCConnections" | "list_vpc_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_connections::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "quicksight"))),
    }
}
