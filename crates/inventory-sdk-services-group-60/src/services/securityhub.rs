use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeActionTargets" | "describe_action_targets" | "DescribeHub" | "describe_hub" | "GetEnabledStandards" | "get_enabled_standards" | "GetInsights" | "get_insights" | "ListAggregatorsV2" | "list_aggregators_v2" | "ListAutomationRules" | "list_automation_rules" | "ListAutomationRulesV2" | "list_automation_rules_v2" | "ListConfigurationPolicies" | "list_configuration_policies" | "ListConnectors" | "list_connectors" | "ListConnectorsV2" | "list_connectors_v2" | "ListEnabledProductsForImport" | "list_enabled_products_for_import" | "ListExportJobsV2" | "list_export_jobs_v2" | "ListFindingAggregators" | "list_finding_aggregators" | "ListFreeTrialStatusesV2" | "list_free_trial_statuses_v2" | "ListInvitations" | "list_invitations" | "ListMembers" | "list_members" | "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeActionTargets" | "describe_action_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_action_targets::invoke(context, input)); future.await }
        "DescribeHub" | "describe_hub" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hub::invoke(context, input)); future.await }
        "GetEnabledStandards" | "get_enabled_standards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_enabled_standards::invoke(context, input)); future.await }
        "GetInsights" | "get_insights" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_insights::invoke(context, input)); future.await }
        "ListAggregatorsV2" | "list_aggregators_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aggregators_v2::invoke(context, input)); future.await }
        "ListAutomationRules" | "list_automation_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automation_rules::invoke(context, input)); future.await }
        "ListAutomationRulesV2" | "list_automation_rules_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automation_rules_v2::invoke(context, input)); future.await }
        "ListConfigurationPolicies" | "list_configuration_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_policies::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListConnectorsV2" | "list_connectors_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors_v2::invoke(context, input)); future.await }
        "ListEnabledProductsForImport" | "list_enabled_products_for_import" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_enabled_products_for_import::invoke(context, input)); future.await }
        "ListExportJobsV2" | "list_export_jobs_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_export_jobs_v2::invoke(context, input)); future.await }
        "ListFindingAggregators" | "list_finding_aggregators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_finding_aggregators::invoke(context, input)); future.await }
        "ListFreeTrialStatusesV2" | "list_free_trial_statuses_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_free_trial_statuses_v2::invoke(context, input)); future.await }
        "ListInvitations" | "list_invitations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_invitations::invoke(context, input)); future.await }
        "ListMembers" | "list_members" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_members::invoke(context, input)); future.await }
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_organization_admin_accounts::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "securityhub"))),
    }
}
