use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListActionConnectors" | "list_action_connectors" => true,
        "ListAgents" | "list_agents" => true,
        "ListAnalyses" | "list_analyses" => true,
        "ListApprovalPolicies" | "list_approval_policies" => true,
        "ListApps" | "list_apps" => true,
        "ListBrands" | "list_brands" => true,
        "ListCustomPermissions" | "list_custom_permissions" => true,
        "ListDashboards" | "list_dashboards" => true,
        "ListDataSets" | "list_data_sets" => true,
        "ListDataSources" | "list_data_sources" => true,
        "ListDlpSettings" | "list_dlp_settings" => true,
        "ListFlows" | "list_flows" => true,
        "ListFolders" | "list_folders" => true,
        "ListGroups" | "list_groups" => true,
        "ListLimitsProfiles" | "list_limits_profiles" => true,
        "ListNamespaces" | "list_namespaces" => true,
        "ListOAuthClientApplications" | "list_o_auth_client_applications" => true,
        "ListRefreshSchedules" | "list_refresh_schedules" => true,
        "ListSpaces" | "list_spaces" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTemplates" | "list_templates" => true,
        "ListThemes" | "list_themes" => true,
        "ListTopics" | "list_topics" => true,
        "ListTopicsV2" | "list_topics_v2" => true,
        "ListVPCConnections" | "list_vpc_connections" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListActionConnectors" | "list_action_connectors" => op_list_action_connectors::invoke(context, input).await,
        "ListAgents" | "list_agents" => op_list_agents::invoke(context, input).await,
        "ListAnalyses" | "list_analyses" => op_list_analyses::invoke(context, input).await,
        "ListApprovalPolicies" | "list_approval_policies" => op_list_approval_policies::invoke(context, input).await,
        "ListApps" | "list_apps" => op_list_apps::invoke(context, input).await,
        "ListBrands" | "list_brands" => op_list_brands::invoke(context, input).await,
        "ListCustomPermissions" | "list_custom_permissions" => op_list_custom_permissions::invoke(context, input).await,
        "ListDashboards" | "list_dashboards" => op_list_dashboards::invoke(context, input).await,
        "ListDataSets" | "list_data_sets" => op_list_data_sets::invoke(context, input).await,
        "ListDataSources" | "list_data_sources" => op_list_data_sources::invoke(context, input).await,
        "ListDlpSettings" | "list_dlp_settings" => op_list_dlp_settings::invoke(context, input).await,
        "ListFlows" | "list_flows" => op_list_flows::invoke(context, input).await,
        "ListFolders" | "list_folders" => op_list_folders::invoke(context, input).await,
        "ListGroups" | "list_groups" => op_list_groups::invoke(context, input).await,
        "ListLimitsProfiles" | "list_limits_profiles" => op_list_limits_profiles::invoke(context, input).await,
        "ListNamespaces" | "list_namespaces" => op_list_namespaces::invoke(context, input).await,
        "ListOAuthClientApplications" | "list_o_auth_client_applications" => op_list_o_auth_client_applications::invoke(context, input).await,
        "ListRefreshSchedules" | "list_refresh_schedules" => op_list_refresh_schedules::invoke(context, input).await,
        "ListSpaces" | "list_spaces" => op_list_spaces::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTemplates" | "list_templates" => op_list_templates::invoke(context, input).await,
        "ListThemes" | "list_themes" => op_list_themes::invoke(context, input).await,
        "ListTopics" | "list_topics" => op_list_topics::invoke(context, input).await,
        "ListTopicsV2" | "list_topics_v2" => op_list_topics_v2::invoke(context, input).await,
        "ListVPCConnections" | "list_vpc_connections" => op_list_vpc_connections::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "quicksight"))),
    }
}
