#[macro_use]
mod support;

#[cfg(test)]
mod consumer_fixture;
#[cfg(test)]
mod consumer_tests;
#[cfg(test)]
use crate as fixture_catalog;

use crate::overlay::{NameError, OperationOverlay, Scope, ServiceOverlay};

macro_rules! services {
    (@declare $module:ident) => { mod $module; };
    (@declare $alias:literal => $source:ident) => {};
    (@build $module:ident) => { $module::overlay($module::NAME) };
    (@build $alias:literal => $source:ident) => { $source::overlay($alias) };
    ($($entry:tt $(=> $source:ident)?),+ $(,)?) => {
        $(services!(@declare $entry $(=> $source)?);)+

        pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
            Ok(vec![$(services!(@build $entry $(=> $source)?)?),+])
        }
    };
}

services![
    accessanalyzer_0,
    account_0,
    account_access_0,
    account_access_runtime_0,
    acm_0,
    acm_pca_0,
    agent_registry_0,
    agent_registry_control_0,
    aiops_0,
    amp_0,
    amplify_0,
    amplifybackend_0,
    amplifyuibuilder_0,
    api_gateway_0,
    apigatewaymanagementapi_0,
    apigatewayv2_0,
    app_mesh_0,
    appconfig_0,
    appconfigdata_0,
    appfabric_0,
    appflow_0,
    appintegrations_0,
    application_auto_scaling_0,
    application_discovery_service_0,
    application_insights_0,
    application_signals_0,
    applicationcostprofiler_0,
    appmonetization_0,
    apprunner_0,
    appstream_0,
    appsync_0,
    arc_region_switch_0,
    arc_zonal_shift_0,
    artifact_0,
    athena_0,
    auditmanager_0,
    auto_scaling_0,
    auto_scaling_plans_0,
    b2bi_0,
    backup_0,
    backup_gateway_0,
    backupsearch_0,
    batch_1,
    bcm_dashboards_0,
    bcm_data_exports_0,
    bcm_pricing_calculator_0,
    bcm_recommended_actions_0,
    bedrock_0,
    bedrock_agent_0,
    bedrock_agent_runtime_0,
    bedrock_agentcore_0,
    bedrock_agentcore_control_0,
    bedrock_data_automation_0,
    bedrock_data_automation_runtime_0,
    bedrock_runtime_0,
    billing_0,
    billingconductor_0,
    braket_0,
    budgets_0,
    chatbot_0,
    chime_0,
    chime_sdk_identity_0,
    chime_sdk_media_pipelines_0,
    chime_sdk_meetings_0,
    chime_sdk_messaging_0,
    chime_sdk_voice_0,
    cleanrooms_0,
    cleanroomsml_0,
    cloud9_0,
    cloudcontrol_0,
    clouddirectory_0,
    cloudformation_0,
    cloudfront_keyvaluestore_0,
    cloudextensions_0,
    cloudhsm_0,
    cloudhsm_v2_0,
    cloudsearch_0,
    cloudsearch_domain_0,
    cloudtrail_0,
    cloudtrail_data_0,
    cloudwatch_events_0,
    cloudwatch_logs_0,
    cloudwatchomni_0,
    codeartifact_0,
    codebuild_0,
    codecatalyst_0,
    codecommit_0,
    codeconnections_0,
    codedeploy_0,
    codeguru_reviewer_0,
    codeguru_security_0,
    codeguruprofiler_0,
    codepipeline_0,
    "codestar-connections" => codeconnections_0,
    codestar_notifications_0,
    cognito_identity_0,
    cognito_identity_provider_0,
    cognito_sync_0,
    comprehend_0,
    comprehendmedical_0,
    compute_optimizer_0,
    compute_optimizer_automation_0,
    config_service_0,
    connect_0,
    connect_contact_lens_0,
    connectcampaigns_0,
    connectcampaignsv2_0,
    connectcases_0,
    connecthealth_0,
    connectparticipant_0,
    continuum_0,
    controlcatalog_0,
    controltower_0,
    cost_and_usage_report_service_0,
    cost_explorer_0,
    cost_optimization_hub_0,
    customer_profiles_0,
];

super::lowering::model_sources! {
    api_gateway_0, apigatewayv2_0, bedrock_agentcore_0, cloudwatchomni_0, amplify_0,
    amplifybackend_0, amplifyuibuilder_0, bcm_pricing_calculator_0, bedrock_data_automation_0,
    comprehendmedical_0, continuum_0, appfabric_0, appflow_0, appintegrations_0,
    arc_region_switch_0, backup_gateway_0, braket_0, chatbot_0, codeconnections_0,
    codeguruprofiler_0, "codestar-connections" => codeconnections_0,
    compute_optimizer_automation_0, connectcampaigns_0, connectcampaignsv2_0, connect_0,
    bedrock_agentcore_control_0, customer_profiles_0, cognito_identity_provider_0,
    cleanrooms_0, codecommit_0, backup_0, chime_sdk_voice_0, cloudwatch_logs_0, bedrock_0,
    bedrock_agent_0, config_service_0, appstream_0, athena_0, cloudformation_0, auditmanager_0,
    appsync_0, chime_0, clouddirectory_0, appconfig_0, auto_scaling_0, cloudtrail_0,
    codebuild_0, cloudwatch_events_0, chime_sdk_messaging_0, codepipeline_0, codedeploy_0,
    codeartifact_0, amp_0, accessanalyzer_0, connectcases_0, acm_0, billingconductor_0,
    billing_0, appmonetization_0, cloudextensions_0,
}

fn regional_arn(
    items: &str,
    member: &str,
    tokens: &Option<(&str, &str)>,
) -> Result<OperationOverlay, NameError> {
    let identity = super::lowering::identity_arn(super::path, member)?;
    let paginator = super::lowering::paginator(super::path, tokens)?;
    support::read(items, identity, Scope::Region, paginator)
}
