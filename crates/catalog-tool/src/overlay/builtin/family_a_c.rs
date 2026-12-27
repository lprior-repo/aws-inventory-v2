mod support;

#[cfg(test)]
mod consumer_fixture;
#[cfg(test)]
mod consumer_tests;
#[cfg(test)]
use crate as fixture_catalog;

use crate::overlay::{NameError, OperationOverlay, Scope, ServiceOverlay};

macro_rules! services {
    ($($name:literal [$($module:ident),*] => [$($part:path),*], [$($review:path),*], $model:expr;)+) => {
        $($(mod $module;)*)+

        pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
            Ok(vec![$(support::reviewed_service($name, &[$($part),*], &[$($review),*], $model)?),+])
        }
    };
}

services! {
    "accessanalyzer" [accessanalyzer_0] => [accessanalyzer_0::plans], [accessanalyzer_0::REVIEWS], accessanalyzer_0::MODEL_DEFERRALS;
    "account" [account_0] => [account_0::plans], [account_0::REVIEWS], &[];
    "account-access" [account_access_0] => [account_access_0::plans], [account_access_0::REVIEWS], &[];
    "account-access-runtime" [account_access_runtime_0] => [], [account_access_runtime_0::REVIEWS], &[];
    "acm" [acm_0] => [acm_0::part_1], [acm_0::REVIEWS], acm_0::MODEL_DEFERRALS;
    "acm-pca" [acm_pca_0] => [acm_pca_0::plans], [acm_pca_0::REVIEWS], &[];
    "agent-registry" [agent_registry_0] => [], [agent_registry_0::REVIEWS], &[];
    "agent-registry-control" [agent_registry_control_0] => [agent_registry_control_0::plans], [agent_registry_control_0::REVIEWS], &[];
    "aiops" [aiops_0] => [aiops_0::plans], [aiops_0::REVIEWS], &[];
    "amp" [amp_0] => [amp_0::plans], [amp_0::REVIEWS], amp_0::MODEL_DEFERRALS;
    "amplify" [amplify_0] => [amplify_0::plans], [], amplify_0::MODEL_DEFERRALS;
    "amplifybackend" [amplifybackend_0] => [amplifybackend_0::plans], [], amplifybackend_0::MODEL_DEFERRALS;
    "amplifyuibuilder" [amplifyuibuilder_0] => [amplifyuibuilder_0::plans], [], amplifyuibuilder_0::MODEL_DEFERRALS;
    "api-gateway" [api_gateway_0] => [api_gateway_0::plans], [api_gateway_0::REVIEWS], api_gateway_0::MODEL_DEFERRALS;
    "apigatewaymanagementapi" [apigatewaymanagementapi_0] => [], [apigatewaymanagementapi_0::REVIEWS], &[];
    "apigatewayv2" [apigatewayv2_0] => [apigatewayv2_0::plans], [apigatewayv2_0::REVIEWS], apigatewayv2_0::MODEL_DEFERRALS;
    "app-mesh" [app_mesh_0] => [app_mesh_0::plans], [app_mesh_0::REVIEWS], &[];
    "appconfig" [appconfig_0] => [appconfig_0::plans], [appconfig_0::REVIEWS], appconfig_0::MODEL_DEFERRALS;
    "appconfigdata" [appconfigdata_0] => [], [appconfigdata_0::REVIEWS], &[];
    "appfabric" [appfabric_0] => [appfabric_0::plans], [appfabric_0::REVIEWS], appfabric_0::MODEL_DEFERRALS;
    "appflow" [appflow_0] => [appflow_0::plans], [appflow_0::REVIEWS], appflow_0::MODEL_DEFERRALS;
    "appintegrations" [appintegrations_0] => [appintegrations_0::plans], [], appintegrations_0::MODEL_DEFERRALS;
    "application-auto-scaling" [application_auto_scaling_0] => [application_auto_scaling_0::plans], [application_auto_scaling_0::REVIEWS], &[];
    "application-discovery-service" [application_discovery_service_0] => [application_discovery_service_0::plans], [application_discovery_service_0::REVIEWS], &[];
    "application-insights" [application_insights_0] => [application_insights_0::plans], [application_insights_0::REVIEWS], &[];
    "application-signals" [application_signals_0] => [application_signals_0::plans], [application_signals_0::REVIEWS], &[];
    "applicationcostprofiler" [applicationcostprofiler_0] => [applicationcostprofiler_0::plans], [applicationcostprofiler_0::REVIEWS], &[];
    "appmonetization" [appmonetization_0] => [appmonetization_0::plans], [], appmonetization_0::MODEL_DEFERRALS;
    "apprunner" [apprunner_0] => [apprunner_0::plans], [apprunner_0::REVIEWS], &[];
    "appstream" [appstream_0] => [appstream_0::plans], [appstream_0::REVIEWS], appstream_0::MODEL_DEFERRALS;
    "appsync" [appsync_0] => [appsync_0::plans], [appsync_0::REVIEWS], appsync_0::MODEL_DEFERRALS;
    "arc-region-switch" [arc_region_switch_0] => [arc_region_switch_0::plans], [arc_region_switch_0::REVIEWS], arc_region_switch_0::MODEL_DEFERRALS;
    "arc-zonal-shift" [arc_zonal_shift_0] => [arc_zonal_shift_0::plans], [arc_zonal_shift_0::REVIEWS], &[];
    "artifact" [artifact_0] => [], [artifact_0::REVIEWS], &[];
    "athena" [athena_0] => [athena_0::plans], [athena_0::REVIEWS], athena_0::MODEL_DEFERRALS;
    "auditmanager" [auditmanager_0] => [auditmanager_0::plans], [auditmanager_0::REVIEWS], auditmanager_0::MODEL_DEFERRALS;
    "auto-scaling" [auto_scaling_0] => [auto_scaling_0::plans], [auto_scaling_0::REVIEWS], auto_scaling_0::MODEL_DEFERRALS;
    "auto-scaling-plans" [auto_scaling_plans_0] => [auto_scaling_plans_0::plans], [auto_scaling_plans_0::REVIEWS], &[];
    "b2bi" [b2bi_0] => [b2bi_0::plans], [b2bi_0::REVIEWS], &[];
    "backup" [backup_0] => [backup_0::plans], [backup_0::REVIEWS], backup_0::MODEL_DEFERRALS;
    "backup-gateway" [backup_gateway_0] => [backup_gateway_0::plans], [], backup_gateway_0::MODEL_DEFERRALS;
    "backupsearch" [backupsearch_0] => [backupsearch_0::plans], [backupsearch_0::REVIEWS], &[];
    "batch" [batch_0, batch_1] => [batch_0::plans, batch_1::plans], [batch_0::REVIEWS, batch_1::REVIEWS], &[];
    "bcm-dashboards" [bcm_dashboards_0] => [bcm_dashboards_0::plans], [bcm_dashboards_0::REVIEWS], &[];
    "bcm-data-exports" [bcm_data_exports_0] => [bcm_data_exports_0::plans], [bcm_data_exports_0::REVIEWS], &[];
    "bcm-pricing-calculator" [bcm_pricing_calculator_0] => [bcm_pricing_calculator_0::plans], [bcm_pricing_calculator_0::REVIEWS], bcm_pricing_calculator_0::MODEL_DEFERRALS;
    "bcm-recommended-actions" [bcm_recommended_actions_0] => [bcm_recommended_actions_0::plans], [], &[];
    "bedrock" [bedrock_0] => [bedrock_0::plans], [bedrock_0::REVIEWS], bedrock_0::MODEL_DEFERRALS;
    "bedrock-agent" [bedrock_agent_0] => [bedrock_agent_0::plans], [bedrock_agent_0::REVIEWS], bedrock_agent_0::MODEL_DEFERRALS;
    "bedrock-agent-runtime" [bedrock_agent_runtime_0] => [bedrock_agent_runtime_0::plans], [bedrock_agent_runtime_0::REVIEWS], &[];
    "bedrock-agentcore" [bedrock_agentcore_0] => [bedrock_agentcore_0::plans], [bedrock_agentcore_0::REVIEWS], bedrock_agentcore_0::MODEL_DEFERRALS;
    "bedrock-agentcore-control" [bedrock_agentcore_control_0, bedrock_agentcore_control_1] => [bedrock_agentcore_control_0::plans, bedrock_agentcore_control_1::plans], [bedrock_agentcore_control_0::REVIEWS, bedrock_agentcore_control_1::REVIEWS], bedrock_agentcore_control_0::MODEL_DEFERRALS;
    "bedrock-data-automation" [bedrock_data_automation_0] => [bedrock_data_automation_0::plans], [], bedrock_data_automation_0::MODEL_DEFERRALS;
    "bedrock-data-automation-runtime" [bedrock_data_automation_runtime_0] => [], [bedrock_data_automation_runtime_0::REVIEWS], &[];
    "bedrock-runtime" [bedrock_runtime_0] => [bedrock_runtime_0::plans], [bedrock_runtime_0::REVIEWS], &[];
    "billing" [billing_0] => [billing_0::plans], [billing_0::REVIEWS], billing_0::MODEL_DEFERRALS;
    "billingconductor" [billingconductor_0] => [billingconductor_0::plans], [billingconductor_0::REVIEWS], billingconductor_0::MODEL_DEFERRALS;
    "braket" [braket_0] => [braket_0::plans], [], braket_0::MODEL_DEFERRALS;
    "budgets" [budgets_0] => [budgets_0::plans], [budgets_0::REVIEWS], &[];
    "chatbot" [chatbot_0] => [chatbot_0::plans], [chatbot_0::REVIEWS], chatbot_0::MODEL_DEFERRALS;
    "chime" [chime_0] => [chime_0::plans], [chime_0::REVIEWS], chime_0::MODEL_DEFERRALS;
    "chime-sdk-identity" [chime_sdk_identity_0] => [chime_sdk_identity_0::plans], [chime_sdk_identity_0::REVIEWS], &[];
    "chime-sdk-media-pipelines" [chime_sdk_media_pipelines_0] => [chime_sdk_media_pipelines_0::plans], [chime_sdk_media_pipelines_0::REVIEWS], &[];
    "chime-sdk-meetings" [chime_sdk_meetings_0] => [chime_sdk_meetings_0::plans], [chime_sdk_meetings_0::REVIEWS], &[];
    "chime-sdk-messaging" [chime_sdk_messaging_0] => [chime_sdk_messaging_0::plans], [chime_sdk_messaging_0::REVIEWS], chime_sdk_messaging_0::MODEL_DEFERRALS;
    "chime-sdk-voice" [chime_sdk_voice_0] => [chime_sdk_voice_0::plans], [chime_sdk_voice_0::REVIEWS], chime_sdk_voice_0::MODEL_DEFERRALS;
    "cleanrooms" [cleanrooms_0] => [cleanrooms_0::plans], [cleanrooms_0::REVIEWS], cleanrooms_0::MODEL_DEFERRALS;
    "cleanroomsml" [cleanroomsml_0] => [cleanroomsml_0::plans], [cleanroomsml_0::REVIEWS], &[];
    "cloud9" [cloud9_0] => [cloud9_0::plans], [cloud9_0::REVIEWS], &[];
    "cloudcontrol" [cloudcontrol_0] => [cloudcontrol_0::plans], [cloudcontrol_0::REVIEWS], &[];
    "clouddirectory" [clouddirectory_0] => [clouddirectory_0::plans], [clouddirectory_0::REVIEWS], clouddirectory_0::MODEL_DEFERRALS;
    "cloudformation" [cloudformation_0, cloudformation_1, cloudformation_2] => [cloudformation_0::plans, cloudformation_1::plans, cloudformation_2::plans], [cloudformation_0::REVIEWS, cloudformation_1::REVIEWS, cloudformation_2::REVIEWS], cloudformation_0::MODEL_DEFERRALS;
    "cloudfront-keyvaluestore" [cloudfront_keyvaluestore_0] => [cloudfront_keyvaluestore_0::plans], [cloudfront_keyvaluestore_0::REVIEWS], &[];
    "cloudextensions" [cloudextensions_0] => [cloudextensions_0::plans], [], cloudextensions_0::MODEL_DEFERRALS;
    "cloudhsm" [cloudhsm_0] => [cloudhsm_0::plans], [cloudhsm_0::REVIEWS], &[];
    "cloudhsm-v2" [cloudhsm_v2_0] => [cloudhsm_v2_0::plans], [cloudhsm_v2_0::REVIEWS], &[];
    "cloudsearch" [cloudsearch_0] => [cloudsearch_0::plans], [cloudsearch_0::REVIEWS], &[];
    "cloudsearch-domain" [cloudsearch_domain_0] => [], [cloudsearch_domain_0::REVIEWS], &[];
    "cloudtrail" [cloudtrail_0] => [cloudtrail_0::plans], [cloudtrail_0::REVIEWS], cloudtrail_0::MODEL_DEFERRALS;
    "cloudtrail-data" [cloudtrail_data_0] => [cloudtrail_data_0::plans], [], &[];
    "cloudwatch-events" [cloudwatch_events_0] => [cloudwatch_events_0::plans], [cloudwatch_events_0::REVIEWS], cloudwatch_events_0::MODEL_DEFERRALS;
    "cloudwatch-logs" [cloudwatch_logs_0] => [cloudwatch_logs_0::plans], [cloudwatch_logs_0::REVIEWS], cloudwatch_logs_0::MODEL_DEFERRALS;
    "cloudwatchomni" [cloudwatchomni_0] => [cloudwatchomni_0::plans], [cloudwatchomni_0::REVIEWS], cloudwatchomni_0::MODEL_DEFERRALS;
    "codeartifact" [codeartifact_0] => [codeartifact_0::plans], [codeartifact_0::REVIEWS], codeartifact_0::MODEL_DEFERRALS;
    "codebuild" [codebuild_0] => [codebuild_0::plans], [codebuild_0::REVIEWS], codebuild_0::MODEL_DEFERRALS;
    "codecatalyst" [codecatalyst_0] => [codecatalyst_0::plans], [], &[];
    "codecommit" [codecommit_0] => [codecommit_0::plans], [codecommit_0::REVIEWS], codecommit_0::MODEL_DEFERRALS;
    "codeconnections" [codeconnections_0] => [codeconnections_0::plans], [], codeconnections_0::MODEL_DEFERRALS;
    "codedeploy" [codedeploy_0] => [codedeploy_0::plans], [codedeploy_0::REVIEWS], codedeploy_0::MODEL_DEFERRALS;
    "codeguru-reviewer" [codeguru_reviewer_0] => [codeguru_reviewer_0::plans], [codeguru_reviewer_0::REVIEWS], &[];
    "codeguru-security" [codeguru_security_0] => [codeguru_security_0::plans], [codeguru_security_0::REVIEWS], &[];
    "codeguruprofiler" [codeguruprofiler_0] => [codeguruprofiler_0::plans], [codeguruprofiler_0::REVIEWS], codeguruprofiler_0::MODEL_DEFERRALS;
    "codepipeline" [codepipeline_0] => [codepipeline_0::plans], [codepipeline_0::REVIEWS], codepipeline_0::MODEL_DEFERRALS;
    "codestar-connections" [] => [codeconnections_0::plans], [], codeconnections_0::MODEL_DEFERRALS;
    "codestar-notifications" [codestar_notifications_0] => [codestar_notifications_0::plans], [codestar_notifications_0::REVIEWS], &[];
    "cognito-identity" [cognito_identity_0] => [cognito_identity_0::plans], [cognito_identity_0::REVIEWS], &[];
    "cognito-identity-provider" [cognito_identity_provider_0] => [cognito_identity_provider_0::plans], [cognito_identity_provider_0::REVIEWS], cognito_identity_provider_0::MODEL_DEFERRALS;
    "cognito-sync" [cognito_sync_0] => [cognito_sync_0::plans], [cognito_sync_0::REVIEWS], &[];
    "comprehend" [comprehend_0] => [comprehend_0::plans], [comprehend_0::REVIEWS], &[];
    "comprehendmedical" [comprehendmedical_0] => [comprehendmedical_0::plans], [], comprehendmedical_0::MODEL_DEFERRALS;
    "compute-optimizer" [compute_optimizer_0] => [compute_optimizer_0::plans], [], &[];
    "compute-optimizer-automation" [compute_optimizer_automation_0] => [compute_optimizer_automation_0::plans], [compute_optimizer_automation_0::REVIEWS], compute_optimizer_automation_0::MODEL_DEFERRALS;
    "config-service" [config_service_0] => [config_service_0::plans], [config_service_0::REVIEWS], config_service_0::MODEL_DEFERRALS;
    "connect" [connect_3, connect_1, connect_2, connect_0] => [connect_3::plans, connect_1::plans, connect_2::plans], [connect_0::REVIEWS, connect_3::REVIEWS, connect_1::REVIEWS, connect_2::REVIEWS], connect_0::MODEL_DEFERRALS;
    "connect-contact-lens" [connect_contact_lens_0] => [connect_contact_lens_0::plans], [], &[];
    "connectcampaigns" [connectcampaigns_0] => [connectcampaigns_0::plans], [], connectcampaigns_0::MODEL_DEFERRALS;
    "connectcampaignsv2" [connectcampaignsv2_0] => [connectcampaignsv2_0::plans], [], connectcampaignsv2_0::MODEL_DEFERRALS;
    "connectcases" [connectcases_0] => [connectcases_0::plans], [connectcases_0::REVIEWS], connectcases_0::MODEL_DEFERRALS;
    "connecthealth" [connecthealth_0] => [connecthealth_0::plans], [connecthealth_0::REVIEWS], &[];
    "connectparticipant" [connectparticipant_0] => [], [connectparticipant_0::REVIEWS], &[];
    "continuum" [continuum_0] => [continuum_0::plans], [continuum_0::REVIEWS], continuum_0::MODEL_DEFERRALS;
    "controlcatalog" [controlcatalog_0] => [controlcatalog_0::plans], [], &[];
    "controltower" [controltower_0] => [controltower_0::part_0], [controltower_0::REVIEWS], &[];
    "cost-and-usage-report-service" [cost_and_usage_report_service_0] => [cost_and_usage_report_service_0::plans], [cost_and_usage_report_service_0::REVIEWS], &[];
    "cost-explorer" [cost_explorer_0] => [cost_explorer_0::plans], [], &[];
    "cost-optimization-hub" [cost_optimization_hub_0] => [cost_optimization_hub_0::plans], [], &[];
    "customer-profiles" [customer_profiles_0] => [customer_profiles_0::plans], [customer_profiles_0::REVIEWS], customer_profiles_0::MODEL_DEFERRALS;
}

pub(in crate::overlay) const MODEL_DEFERRALS: &[(&str, &[&str])] = &[
    ("api-gateway", api_gateway_0::MODEL_DEFERRALS),
    ("apigatewayv2", apigatewayv2_0::MODEL_DEFERRALS),
    ("bedrock-agentcore", bedrock_agentcore_0::MODEL_DEFERRALS),
    ("cloudwatchomni", cloudwatchomni_0::MODEL_DEFERRALS),
    ("amplify", amplify_0::MODEL_DEFERRALS),
    ("amplifybackend", amplifybackend_0::MODEL_DEFERRALS),
    ("amplifyuibuilder", amplifyuibuilder_0::MODEL_DEFERRALS),
    (
        "bcm-pricing-calculator",
        bcm_pricing_calculator_0::MODEL_DEFERRALS,
    ),
    (
        "bedrock-data-automation",
        bedrock_data_automation_0::MODEL_DEFERRALS,
    ),
    ("comprehendmedical", comprehendmedical_0::MODEL_DEFERRALS),
    ("continuum", continuum_0::MODEL_DEFERRALS),
    ("appfabric", appfabric_0::MODEL_DEFERRALS),
    ("appflow", appflow_0::MODEL_DEFERRALS),
    ("appintegrations", appintegrations_0::MODEL_DEFERRALS),
    ("arc-region-switch", arc_region_switch_0::MODEL_DEFERRALS),
    ("backup-gateway", backup_gateway_0::MODEL_DEFERRALS),
    ("braket", braket_0::MODEL_DEFERRALS),
    ("chatbot", chatbot_0::MODEL_DEFERRALS),
    ("codeconnections", codeconnections_0::MODEL_DEFERRALS),
    ("codeguruprofiler", codeguruprofiler_0::MODEL_DEFERRALS),
    ("codestar-connections", codeconnections_0::MODEL_DEFERRALS),
    (
        "compute-optimizer-automation",
        compute_optimizer_automation_0::MODEL_DEFERRALS,
    ),
    ("connectcampaigns", connectcampaigns_0::MODEL_DEFERRALS),
    ("connectcampaignsv2", connectcampaignsv2_0::MODEL_DEFERRALS),
    ("connect", connect_0::MODEL_DEFERRALS),
    (
        "bedrock-agentcore-control",
        bedrock_agentcore_control_0::MODEL_DEFERRALS,
    ),
    ("customer-profiles", customer_profiles_0::MODEL_DEFERRALS),
    (
        "cognito-identity-provider",
        cognito_identity_provider_0::MODEL_DEFERRALS,
    ),
    ("cleanrooms", cleanrooms_0::MODEL_DEFERRALS),
    ("codecommit", codecommit_0::MODEL_DEFERRALS),
    ("backup", backup_0::MODEL_DEFERRALS),
    ("chime-sdk-voice", chime_sdk_voice_0::MODEL_DEFERRALS),
    ("cloudwatch-logs", cloudwatch_logs_0::MODEL_DEFERRALS),
    ("bedrock", bedrock_0::MODEL_DEFERRALS),
    ("bedrock-agent", bedrock_agent_0::MODEL_DEFERRALS),
    ("config-service", config_service_0::MODEL_DEFERRALS),
    ("appstream", appstream_0::MODEL_DEFERRALS),
    ("athena", athena_0::MODEL_DEFERRALS),
    ("cloudformation", cloudformation_0::MODEL_DEFERRALS),
    ("auditmanager", auditmanager_0::MODEL_DEFERRALS),
    ("appsync", appsync_0::MODEL_DEFERRALS),
    ("chime", chime_0::MODEL_DEFERRALS),
    ("clouddirectory", clouddirectory_0::MODEL_DEFERRALS),
    ("appconfig", appconfig_0::MODEL_DEFERRALS),
    ("auto-scaling", auto_scaling_0::MODEL_DEFERRALS),
    ("cloudtrail", cloudtrail_0::MODEL_DEFERRALS),
    ("codebuild", codebuild_0::MODEL_DEFERRALS),
    ("cloudwatch-events", cloudwatch_events_0::MODEL_DEFERRALS),
    (
        "chime-sdk-messaging",
        chime_sdk_messaging_0::MODEL_DEFERRALS,
    ),
    ("codepipeline", codepipeline_0::MODEL_DEFERRALS),
    ("codedeploy", codedeploy_0::MODEL_DEFERRALS),
    ("codeartifact", codeartifact_0::MODEL_DEFERRALS),
    ("amp", amp_0::MODEL_DEFERRALS),
    ("accessanalyzer", accessanalyzer_0::MODEL_DEFERRALS),
    ("connectcases", connectcases_0::MODEL_DEFERRALS),
    ("acm", acm_0::MODEL_DEFERRALS),
    ("billingconductor", billingconductor_0::MODEL_DEFERRALS),
    ("billing", billing_0::MODEL_DEFERRALS),
    ("appmonetization", appmonetization_0::MODEL_DEFERRALS),
    ("cloudextensions", cloudextensions_0::MODEL_DEFERRALS),
];

fn regional_arn(
    items: &str,
    member: &str,
    tokens: Option<(&str, &str)>,
) -> Result<OperationOverlay, NameError> {
    let identity = super::lowering::identity_arn(super::path, member)?;
    let paginator = super::lowering::paginator(super::path, tokens)?;
    support::read(items, identity, Scope::Region, paginator)
}
