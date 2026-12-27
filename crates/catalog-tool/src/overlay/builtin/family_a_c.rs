mod accessanalyzer_0;
mod account_0;
mod account_access_0;
mod account_access_runtime_0;
mod acm_0;
mod acm_pca_0;
mod agent_registry_0;
mod agent_registry_control_0;
mod aiops_0;
mod amp_0;
mod amplify_0;
mod amplifybackend_0;
mod amplifyuibuilder_0;
mod api_gateway_0;
mod apigatewaymanagementapi_0;
mod apigatewayv2_0;
mod app_mesh_0;
mod appconfig_0;
mod appconfigdata_0;
mod appfabric_0;
mod appflow_0;
mod appintegrations_0;
mod application_auto_scaling_0;
mod application_discovery_service_0;
mod application_insights_0;
mod application_signals_0;
mod applicationcostprofiler_0;
mod appmonetization_0;
mod apprunner_0;
mod appstream_0;
mod appsync_0;
mod arc_region_switch_0;
mod arc_zonal_shift_0;
mod artifact_0;
mod athena_0;
mod auditmanager_0;
mod auto_scaling_0;
mod auto_scaling_plans_0;
mod b2bi_0;
mod backup_0;
mod backup_gateway_0;
mod backupsearch_0;
mod batch_0;
mod batch_1;
mod bcm_dashboards_0;
mod bcm_data_exports_0;
mod bcm_pricing_calculator_0;
mod bcm_recommended_actions_0;
mod bedrock_0;
mod bedrock_agent_0;
mod bedrock_agent_runtime_0;
mod bedrock_agentcore_0;
mod bedrock_agentcore_control_0;
mod bedrock_agentcore_control_1;
mod bedrock_data_automation_0;
mod bedrock_data_automation_runtime_0;
mod bedrock_runtime_0;
mod billing_0;
mod billingconductor_0;
mod braket_0;
mod budgets_0;
mod chatbot_0;
mod chime_0;
mod chime_sdk_identity_0;
mod chime_sdk_media_pipelines_0;
mod chime_sdk_meetings_0;
mod chime_sdk_messaging_0;
mod chime_sdk_voice_0;
mod cleanrooms_0;
mod cleanroomsml_0;
mod cloud9_0;
mod cloudcontrol_0;
mod clouddirectory_0;
mod cloudextensions_0;
mod cloudformation_0;
mod cloudformation_1;
mod cloudformation_2;
mod cloudfront_keyvaluestore_0;
mod cloudhsm_0;
mod cloudhsm_v2_0;
mod cloudsearch_0;
mod cloudsearch_domain_0;
mod cloudtrail_0;
mod cloudtrail_data_0;
mod cloudwatch_events_0;
mod cloudwatch_logs_0;
mod cloudwatchomni_0;
mod codeartifact_0;
mod codebuild_0;
mod codecatalyst_0;
mod codecommit_0;
mod codeconnections_0;
mod codedeploy_0;
mod codeguru_reviewer_0;
mod codeguru_security_0;
mod codeguruprofiler_0;
mod codepipeline_0;
mod codestar_notifications_0;
mod cognito_identity_0;
mod cognito_identity_provider_0;
mod cognito_sync_0;
mod comprehend_0;
mod comprehendmedical_0;
mod compute_optimizer_0;
mod compute_optimizer_automation_0;
mod config_service_0;
mod connect_0;
mod connect_1;
mod connect_2;
mod connect_3;
mod connect_contact_lens_0;
mod connectcampaigns_0;
mod connectcampaignsv2_0;
mod connectcases_0;
mod connecthealth_0;
mod connectparticipant_0;
mod continuum_0;
mod controlcatalog_0;
mod controltower_0;
mod cost_and_usage_report_service_0;
mod cost_explorer_0;
mod cost_optimization_hub_0;
mod customer_profiles_0;
mod support;

#[cfg(test)]
mod consumer_fixture;
#[cfg(test)]
mod consumer_tests;
#[cfg(test)]
use crate as fixture_catalog;

use crate::overlay::{NameError, OperationOverlay, Scope, ServiceOverlay};

macro_rules! services {
    ($($name:literal => [$($part:path),*], [$($review:path),*], $model:expr;)+) => {
        pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
            Ok(vec![$(support::reviewed_service($name, &[$($part),*], &[$($review),*], $model)?),+])
        }
    };
}

services! {
    "accessanalyzer" => [accessanalyzer_0::part_0], [accessanalyzer_0::REVIEWS], accessanalyzer_0::MODEL_DEFERRALS;
    "account" => [account_0::part_0], [account_0::REVIEWS], &[];
    "account-access" => [account_access_0::part_0], [account_access_0::REVIEWS], &[];
    "account-access-runtime" => [], [account_access_runtime_0::REVIEWS], &[];
    "acm" => [acm_0::part_0, acm_0::part_1], [acm_0::REVIEWS], acm_0::MODEL_DEFERRALS;
    "acm-pca" => [acm_pca_0::part_0], [acm_pca_0::REVIEWS], &[];
    "agent-registry" => [], [agent_registry_0::REVIEWS], &[];
    "agent-registry-control" => [agent_registry_control_0::part_0], [agent_registry_control_0::REVIEWS], &[];
    "aiops" => [aiops_0::part_0], [aiops_0::REVIEWS], &[];
    "amp" => [amp_0::part_0, amp_0::part_1], [amp_0::REVIEWS], amp_0::MODEL_DEFERRALS;
    "amplify" => [amplify_0::part_0], [], amplify_0::MODEL_DEFERRALS;
    "amplifybackend" => [amplifybackend_0::part_0], [], amplifybackend_0::MODEL_DEFERRALS;
    "amplifyuibuilder" => [amplifyuibuilder_0::part_0], [], amplifyuibuilder_0::MODEL_DEFERRALS;
    "api-gateway" => [api_gateway_0::part_1, api_gateway_0::part_2, api_gateway_0::part_3, api_gateway_0::part_4],
        [api_gateway_0::REVIEWS], api_gateway_0::MODEL_DEFERRALS;
    "apigatewaymanagementapi" => [], [apigatewaymanagementapi_0::REVIEWS], &[];
    "apigatewayv2" => [apigatewayv2_0::part_0, apigatewayv2_0::part_1, apigatewayv2_0::part_2, apigatewayv2_0::part_3, apigatewayv2_0::part_4],
        [apigatewayv2_0::REVIEWS], apigatewayv2_0::MODEL_DEFERRALS;
    "app-mesh" => [app_mesh_0::part_0, app_mesh_0::part_1], [app_mesh_0::REVIEWS], &[];
    "appconfig" => [appconfig_0::part_0, appconfig_0::part_1, appconfig_0::part_2],
        [appconfig_0::REVIEWS], appconfig_0::MODEL_DEFERRALS;
    "appconfigdata" => [], [appconfigdata_0::REVIEWS], &[];
    "appfabric" => [appfabric_0::part_0], [appfabric_0::REVIEWS], appfabric_0::MODEL_DEFERRALS;
    "appflow" => [appflow_0::part_0], [appflow_0::REVIEWS], appflow_0::MODEL_DEFERRALS;
    "appintegrations" => [appintegrations_0::part_0, appintegrations_0::part_1], [], appintegrations_0::MODEL_DEFERRALS;
    "application-auto-scaling" => [application_auto_scaling_0::part_0], [application_auto_scaling_0::REVIEWS], &[];
    "application-discovery-service" => [application_discovery_service_0::part_0], [application_discovery_service_0::REVIEWS], &[];
    "application-insights" => [application_insights_0::part_0, application_insights_0::part_1], [application_insights_0::REVIEWS], &[];
    "application-signals" => [application_signals_0::part_0], [application_signals_0::REVIEWS], &[];
    "applicationcostprofiler" => [applicationcostprofiler_0::part_0], [applicationcostprofiler_0::REVIEWS], &[];
    "appmonetization" => [appmonetization_0::part_0], [], appmonetization_0::MODEL_DEFERRALS;
    "apprunner" => [apprunner_0::part_0, apprunner_0::part_1, apprunner_0::part_2], [apprunner_0::REVIEWS], &[];
    "appstream" => [appstream_0::part_1, appstream_0::part_2], [appstream_0::REVIEWS], appstream_0::MODEL_DEFERRALS;
    "appsync" => [appsync_0::part_0, appsync_0::part_1, appsync_0::part_2], [appsync_0::REVIEWS], appsync_0::MODEL_DEFERRALS;
    "arc-region-switch" => [arc_region_switch_0::part_0], [arc_region_switch_0::REVIEWS], arc_region_switch_0::MODEL_DEFERRALS;
    "arc-zonal-shift" => [arc_zonal_shift_0::part_0], [arc_zonal_shift_0::REVIEWS], &[];
    "artifact" => [], [artifact_0::REVIEWS], &[];
    "athena" => [athena_0::part_1], [athena_0::REVIEWS], athena_0::MODEL_DEFERRALS;
    "auditmanager" => [auditmanager_0::part_0, auditmanager_0::part_1], [auditmanager_0::REVIEWS], auditmanager_0::MODEL_DEFERRALS;
    "auto-scaling" => [auto_scaling_0::part_0, auto_scaling_0::part_1, auto_scaling_0::part_2],
        [auto_scaling_0::REVIEWS], auto_scaling_0::MODEL_DEFERRALS;
    "auto-scaling-plans" => [auto_scaling_plans_0::part_0], [auto_scaling_plans_0::REVIEWS], &[];
    "b2bi" => [b2bi_0::part_0, b2bi_0::part_1], [b2bi_0::REVIEWS], &[];
    "backup" => [backup_0::part_0, backup_0::part_1, backup_0::part_2, backup_0::part_3, backup_0::part_4],
        [backup_0::REVIEWS], backup_0::MODEL_DEFERRALS;
    "backup-gateway" => [backup_gateway_0::part_0, backup_gateway_0::part_1], [], backup_gateway_0::MODEL_DEFERRALS;
    "backupsearch" => [backupsearch_0::part_0], [backupsearch_0::REVIEWS], &[];
    "batch" => [batch_0::part_0, batch_1::part_1], [batch_0::REVIEWS, batch_1::REVIEWS], &[];
    "bcm-dashboards" => [bcm_dashboards_0::part_0], [bcm_dashboards_0::REVIEWS], &[];
    "bcm-data-exports" => [bcm_data_exports_0::part_0], [bcm_data_exports_0::REVIEWS], &[];
    "bcm-pricing-calculator" => [bcm_pricing_calculator_0::part_0, bcm_pricing_calculator_0::part_1],
        [bcm_pricing_calculator_0::REVIEWS], bcm_pricing_calculator_0::MODEL_DEFERRALS;
    "bcm-recommended-actions" => [bcm_recommended_actions_0::part_0], [], &[];
    "bedrock" => [bedrock_0::part_1, bedrock_0::part_2, bedrock_0::part_3, bedrock_0::part_5],
        [bedrock_0::REVIEWS], bedrock_0::MODEL_DEFERRALS;
    "bedrock-agent" => [bedrock_agent_0::part_0, bedrock_agent_0::part_1, bedrock_agent_0::part_2],
        [bedrock_agent_0::REVIEWS], bedrock_agent_0::MODEL_DEFERRALS;
    "bedrock-agent-runtime" => [bedrock_agent_runtime_0::part_0], [bedrock_agent_runtime_0::REVIEWS], &[];
    "bedrock-agentcore" => [bedrock_agentcore_0::part_0, bedrock_agentcore_0::part_1],
        [bedrock_agentcore_0::REVIEWS], bedrock_agentcore_0::MODEL_DEFERRALS;
    "bedrock-agentcore-control" => [bedrock_agentcore_control_0::part_0, bedrock_agentcore_control_0::part_1, bedrock_agentcore_control_0::part_2, bedrock_agentcore_control_0::part_3, bedrock_agentcore_control_1::part_4, bedrock_agentcore_control_1::part_0],
        [bedrock_agentcore_control_0::REVIEWS, bedrock_agentcore_control_1::REVIEWS], bedrock_agentcore_control_0::MODEL_DEFERRALS;
    "bedrock-data-automation" => [bedrock_data_automation_0::part_0], [], bedrock_data_automation_0::MODEL_DEFERRALS;
    "bedrock-data-automation-runtime" => [], [bedrock_data_automation_runtime_0::REVIEWS], &[];
    "bedrock-runtime" => [bedrock_runtime_0::part_0], [bedrock_runtime_0::REVIEWS], &[];
    "billing" => [billing_0::part_0], [billing_0::REVIEWS], billing_0::MODEL_DEFERRALS;
    "billingconductor" => [billingconductor_0::part_0, billingconductor_0::part_1],
        [billingconductor_0::REVIEWS], billingconductor_0::MODEL_DEFERRALS;
    "braket" => [braket_0::part_0], [], braket_0::MODEL_DEFERRALS;
    "budgets" => [budgets_0::part_0], [budgets_0::REVIEWS], &[];
    "chatbot" => [chatbot_0::part_0, chatbot_0::part_1], [chatbot_0::REVIEWS], chatbot_0::MODEL_DEFERRALS;
    "chime" => [chime_0::part_0], [chime_0::REVIEWS], chime_0::MODEL_DEFERRALS;
    "chime-sdk-identity" => [chime_sdk_identity_0::part_0], [chime_sdk_identity_0::REVIEWS], &[];
    "chime-sdk-media-pipelines" => [chime_sdk_media_pipelines_0::part_0, chime_sdk_media_pipelines_0::part_1],
        [chime_sdk_media_pipelines_0::REVIEWS], &[];
    "chime-sdk-meetings" => [chime_sdk_meetings_0::part_0], [chime_sdk_meetings_0::REVIEWS], &[];
    "chime-sdk-messaging" => [chime_sdk_messaging_0::part_0], [chime_sdk_messaging_0::REVIEWS], chime_sdk_messaging_0::MODEL_DEFERRALS;
    "chime-sdk-voice" => [chime_sdk_voice_0::part_0, chime_sdk_voice_0::part_1, chime_sdk_voice_0::part_2],
        [chime_sdk_voice_0::REVIEWS], chime_sdk_voice_0::MODEL_DEFERRALS;
    "cleanrooms" => [cleanrooms_0::part_0, cleanrooms_0::part_1, cleanrooms_0::part_2],
        [cleanrooms_0::REVIEWS], cleanrooms_0::MODEL_DEFERRALS;
    "cleanroomsml" => [cleanroomsml_0::part_0, cleanroomsml_0::part_1], [cleanroomsml_0::REVIEWS], &[];
    "cloud9" => [cloud9_0::part_0], [cloud9_0::REVIEWS], &[];
    "cloudcontrol" => [cloudcontrol_0::part_0], [cloudcontrol_0::REVIEWS], &[];
    "clouddirectory" => [clouddirectory_0::part_0, clouddirectory_0::part_1],
        [clouddirectory_0::REVIEWS], clouddirectory_0::MODEL_DEFERRALS;
    "cloudformation" => [cloudformation_0::part_0, cloudformation_1::part_1, cloudformation_2::part_2],
        [cloudformation_0::REVIEWS, cloudformation_1::REVIEWS, cloudformation_2::REVIEWS], cloudformation_0::MODEL_DEFERRALS;
    "cloudfront-keyvaluestore" => [cloudfront_keyvaluestore_0::part_0], [cloudfront_keyvaluestore_0::REVIEWS], &[];
    "cloudextensions" => [cloudextensions_0::part_0], [], cloudextensions_0::MODEL_DEFERRALS;
    "cloudhsm" => [cloudhsm_0::part_0, cloudhsm_0::part_1], [cloudhsm_0::REVIEWS], &[];
    "cloudhsm-v2" => [cloudhsm_v2_0::part_0], [cloudhsm_v2_0::REVIEWS], &[];
    "cloudsearch" => [cloudsearch_0::part_0], [cloudsearch_0::REVIEWS], &[];
    "cloudsearch-domain" => [], [cloudsearch_domain_0::REVIEWS], &[];
    "cloudtrail" => [cloudtrail_0::part_0, cloudtrail_0::part_1], [cloudtrail_0::REVIEWS], cloudtrail_0::MODEL_DEFERRALS;
    "cloudtrail-data" => [cloudtrail_data_0::part_0], [], &[];
    "cloudwatch-events" => [cloudwatch_events_0::part_0, cloudwatch_events_0::part_1],
        [cloudwatch_events_0::REVIEWS], cloudwatch_events_0::MODEL_DEFERRALS;
    "cloudwatch-logs" => [cloudwatch_logs_0::part_0, cloudwatch_logs_0::part_1, cloudwatch_logs_0::part_2, cloudwatch_logs_0::part_3],
        [cloudwatch_logs_0::REVIEWS], cloudwatch_logs_0::MODEL_DEFERRALS;
    "cloudwatchomni" => [cloudwatchomni_0::part_0, cloudwatchomni_0::part_1, cloudwatchomni_0::part_2],
        [cloudwatchomni_0::REVIEWS], cloudwatchomni_0::MODEL_DEFERRALS;
    "codeartifact" => [codeartifact_0::part_0, codeartifact_0::part_1], [codeartifact_0::REVIEWS], codeartifact_0::MODEL_DEFERRALS;
    "codebuild" => [codebuild_0::part_0, codebuild_0::part_1, codebuild_0::part_2],
        [codebuild_0::REVIEWS], codebuild_0::MODEL_DEFERRALS;
    "codecatalyst" => [codecatalyst_0::part_0], [], &[];
    "codecommit" => [codecommit_0::part_0, codecommit_0::part_1], [codecommit_0::REVIEWS], codecommit_0::MODEL_DEFERRALS;
    "codeconnections" => [codeconnections_0::part_0], [], codeconnections_0::MODEL_DEFERRALS;
    "codedeploy" => [codedeploy_0::part_0, codedeploy_0::part_1], [codedeploy_0::REVIEWS], codedeploy_0::MODEL_DEFERRALS;
    "codeguru-reviewer" => [codeguru_reviewer_0::part_0], [codeguru_reviewer_0::REVIEWS], &[];
    "codeguru-security" => [codeguru_security_0::part_0], [codeguru_security_0::REVIEWS], &[];
    "codeguruprofiler" => [codeguruprofiler_0::part_0], [codeguruprofiler_0::REVIEWS], codeguruprofiler_0::MODEL_DEFERRALS;
    "codepipeline" => [codepipeline_0::part_0, codepipeline_0::part_1], [codepipeline_0::REVIEWS], codepipeline_0::MODEL_DEFERRALS;
    "codestar-connections" => [codeconnections_0::part_0], [], codeconnections_0::MODEL_DEFERRALS;
    "codestar-notifications" => [codestar_notifications_0::part_0], [codestar_notifications_0::REVIEWS], &[];
    "cognito-identity" => [cognito_identity_0::part_0], [cognito_identity_0::REVIEWS], &[];
    "cognito-identity-provider" => [cognito_identity_provider_0::part_1, cognito_identity_provider_0::part_2],
        [cognito_identity_provider_0::REVIEWS], cognito_identity_provider_0::MODEL_DEFERRALS;
    "cognito-sync" => [cognito_sync_0::part_0], [cognito_sync_0::REVIEWS], &[];
    "comprehend" => [comprehend_0::part_1, comprehend_0::part_2], [comprehend_0::REVIEWS], &[];
    "comprehendmedical" => [comprehendmedical_0::part_0], [], comprehendmedical_0::MODEL_DEFERRALS;
    "compute-optimizer" => [compute_optimizer_0::part_0], [], &[];
    "compute-optimizer-automation" => [compute_optimizer_automation_0::part_0],
        [compute_optimizer_automation_0::REVIEWS], compute_optimizer_automation_0::MODEL_DEFERRALS;
    "config-service" => [config_service_0::part_0, config_service_0::part_1, config_service_0::part_2],
        [config_service_0::REVIEWS], config_service_0::MODEL_DEFERRALS;
    "connect" => [connect_3::part_0, connect_3::part_1, connect_1::part_0, connect_1::part_1, connect_1::part_2, connect_2::part_1],
        [connect_0::REVIEWS, connect_3::REVIEWS, connect_1::REVIEWS, connect_2::REVIEWS], connect_0::MODEL_DEFERRALS;
    "connect-contact-lens" => [connect_contact_lens_0::part_0], [], &[];
    "connectcampaigns" => [connectcampaigns_0::part_0], [], connectcampaigns_0::MODEL_DEFERRALS;
    "connectcampaignsv2" => [connectcampaignsv2_0::part_0], [], connectcampaignsv2_0::MODEL_DEFERRALS;
    "connectcases" => [connectcases_0::part_0, connectcases_0::part_1], [connectcases_0::REVIEWS], connectcases_0::MODEL_DEFERRALS;
    "connecthealth" => [connecthealth_0::part_0], [connecthealth_0::REVIEWS], &[];
    "connectparticipant" => [], [connectparticipant_0::REVIEWS], &[];
    "continuum" => [continuum_0::part_0], [continuum_0::REVIEWS], continuum_0::MODEL_DEFERRALS;
    "controlcatalog" => [controlcatalog_0::part_0], [], &[];
    "controltower" => [controltower_0::part_0], [controltower_0::REVIEWS], &[];
    "cost-and-usage-report-service" => [cost_and_usage_report_service_0::part_0], [cost_and_usage_report_service_0::REVIEWS], &[];
    "cost-explorer" => [cost_explorer_0::part_0, cost_explorer_0::part_1, cost_explorer_0::part_2], [], &[];
    "cost-optimization-hub" => [cost_optimization_hub_0::part_0], [], &[];
    "customer-profiles" => [customer_profiles_0::part_1, customer_profiles_0::part_2, customer_profiles_0::part_3],
        [customer_profiles_0::REVIEWS], customer_profiles_0::MODEL_DEFERRALS;
}

// These lists classify no new calls; they only opt explicit hand deferrals
// into rebuilding the diagnostic text from Smithy.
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
