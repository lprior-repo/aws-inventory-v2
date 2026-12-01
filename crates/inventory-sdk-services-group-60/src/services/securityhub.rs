use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "securityhub/op_describe_action_targets.rs"]
mod op_describe_action_targets;
#[path = "securityhub/op_describe_hub.rs"]
mod op_describe_hub;
#[path = "securityhub/op_get_enabled_standards.rs"]
mod op_get_enabled_standards;
#[path = "securityhub/op_get_insights.rs"]
mod op_get_insights;
#[path = "securityhub/op_list_aggregators_v2.rs"]
mod op_list_aggregators_v2;
#[path = "securityhub/op_list_automation_rules.rs"]
mod op_list_automation_rules;
#[path = "securityhub/op_list_automation_rules_v2.rs"]
mod op_list_automation_rules_v2;
#[path = "securityhub/op_list_configuration_policies.rs"]
mod op_list_configuration_policies;
#[path = "securityhub/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "securityhub/op_list_connectors_v2.rs"]
mod op_list_connectors_v2;
#[path = "securityhub/op_list_enabled_products_for_import.rs"]
mod op_list_enabled_products_for_import;
#[path = "securityhub/op_list_export_jobs_v2.rs"]
mod op_list_export_jobs_v2;
#[path = "securityhub/op_list_finding_aggregators.rs"]
mod op_list_finding_aggregators;
#[path = "securityhub/op_list_free_trial_statuses_v2.rs"]
mod op_list_free_trial_statuses_v2;
#[path = "securityhub/op_list_invitations.rs"]
mod op_list_invitations;
#[path = "securityhub/op_list_members.rs"]
mod op_list_members;
#[path = "securityhub/op_list_organization_admin_accounts.rs"]
mod op_list_organization_admin_accounts;
#[path = "securityhub/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_securityhub::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_securityhub::Client>("aws_sdk_securityhub", context.max_body_bytes(), || {
        let config = aws_sdk_securityhub::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_securityhub::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeActionTargets" | "describe_action_targets" => true,
        "DescribeHub" | "describe_hub" => true,
        "GetEnabledStandards" | "get_enabled_standards" => true,
        "GetInsights" | "get_insights" => true,
        "ListAggregatorsV2" | "list_aggregators_v2" => true,
        "ListAutomationRules" | "list_automation_rules" => true,
        "ListAutomationRulesV2" | "list_automation_rules_v2" => true,
        "ListConfigurationPolicies" | "list_configuration_policies" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListConnectorsV2" | "list_connectors_v2" => true,
        "ListEnabledProductsForImport" | "list_enabled_products_for_import" => true,
        "ListExportJobsV2" | "list_export_jobs_v2" => true,
        "ListFindingAggregators" | "list_finding_aggregators" => true,
        "ListFreeTrialStatusesV2" | "list_free_trial_statuses_v2" => true,
        "ListInvitations" | "list_invitations" => true,
        "ListMembers" | "list_members" => true,
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeActionTargets" | "describe_action_targets" => op_describe_action_targets::invoke(context, input).await,
        "DescribeHub" | "describe_hub" => op_describe_hub::invoke(context, input).await,
        "GetEnabledStandards" | "get_enabled_standards" => op_get_enabled_standards::invoke(context, input).await,
        "GetInsights" | "get_insights" => op_get_insights::invoke(context, input).await,
        "ListAggregatorsV2" | "list_aggregators_v2" => op_list_aggregators_v2::invoke(context, input).await,
        "ListAutomationRules" | "list_automation_rules" => op_list_automation_rules::invoke(context, input).await,
        "ListAutomationRulesV2" | "list_automation_rules_v2" => op_list_automation_rules_v2::invoke(context, input).await,
        "ListConfigurationPolicies" | "list_configuration_policies" => op_list_configuration_policies::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListConnectorsV2" | "list_connectors_v2" => op_list_connectors_v2::invoke(context, input).await,
        "ListEnabledProductsForImport" | "list_enabled_products_for_import" => op_list_enabled_products_for_import::invoke(context, input).await,
        "ListExportJobsV2" | "list_export_jobs_v2" => op_list_export_jobs_v2::invoke(context, input).await,
        "ListFindingAggregators" | "list_finding_aggregators" => op_list_finding_aggregators::invoke(context, input).await,
        "ListFreeTrialStatusesV2" | "list_free_trial_statuses_v2" => op_list_free_trial_statuses_v2::invoke(context, input).await,
        "ListInvitations" | "list_invitations" => op_list_invitations::invoke(context, input).await,
        "ListMembers" | "list_members" => op_list_members::invoke(context, input).await,
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => op_list_organization_admin_accounts::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "securityhub"))),
    }
}
