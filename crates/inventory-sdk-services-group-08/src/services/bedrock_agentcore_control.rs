use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "bedrock_agentcore_control/op_get_agent_insight_store.rs"]
mod op_get_agent_insight_store;
#[path = "bedrock_agentcore_control/op_get_browser.rs"]
mod op_get_browser;
#[path = "bedrock_agentcore_control/op_get_code_interpreter.rs"]
mod op_get_code_interpreter;
#[path = "bedrock_agentcore_control/op_list_agent_insight_stores.rs"]
mod op_list_agent_insight_stores;
#[path = "bedrock_agentcore_control/op_list_agent_runtime_endpoints.rs"]
mod op_list_agent_runtime_endpoints;
#[path = "bedrock_agentcore_control/op_list_agent_runtimes.rs"]
mod op_list_agent_runtimes;
#[path = "bedrock_agentcore_control/op_list_api_key_credential_providers.rs"]
mod op_list_api_key_credential_providers;
#[path = "bedrock_agentcore_control/op_list_browser_profiles.rs"]
mod op_list_browser_profiles;
#[path = "bedrock_agentcore_control/op_list_browsers.rs"]
mod op_list_browsers;
#[path = "bedrock_agentcore_control/op_list_capacity_providers.rs"]
mod op_list_capacity_providers;
#[path = "bedrock_agentcore_control/op_list_code_interpreters.rs"]
mod op_list_code_interpreters;
#[path = "bedrock_agentcore_control/op_list_configuration_bundles.rs"]
mod op_list_configuration_bundles;
#[path = "bedrock_agentcore_control/op_list_consent_portals.rs"]
mod op_list_consent_portals;
#[path = "bedrock_agentcore_control/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "bedrock_agentcore_control/op_list_gateway_rate_limits.rs"]
mod op_list_gateway_rate_limits;
#[path = "bedrock_agentcore_control/op_list_gateway_targets.rs"]
mod op_list_gateway_targets;
#[path = "bedrock_agentcore_control/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "bedrock_agentcore_control/op_list_harness_endpoints.rs"]
mod op_list_harness_endpoints;
#[path = "bedrock_agentcore_control/op_list_harnesses.rs"]
mod op_list_harnesses;
#[path = "bedrock_agentcore_control/op_list_memories.rs"]
mod op_list_memories;
#[path = "bedrock_agentcore_control/op_list_oauth2_credential_providers.rs"]
mod op_list_oauth2_credential_providers;
#[path = "bedrock_agentcore_control/op_list_online_evaluation_configs.rs"]
mod op_list_online_evaluation_configs;
#[path = "bedrock_agentcore_control/op_list_payment_connectors.rs"]
mod op_list_payment_connectors;
#[path = "bedrock_agentcore_control/op_list_payment_credential_providers.rs"]
mod op_list_payment_credential_providers;
#[path = "bedrock_agentcore_control/op_list_payment_managers.rs"]
mod op_list_payment_managers;
#[path = "bedrock_agentcore_control/op_list_policy_engine_summaries.rs"]
mod op_list_policy_engine_summaries;
#[path = "bedrock_agentcore_control/op_list_policy_summaries.rs"]
mod op_list_policy_summaries;
#[path = "bedrock_agentcore_control/op_list_registries.rs"]
mod op_list_registries;
#[path = "bedrock_agentcore_control/op_list_workload_identities.rs"]
mod op_list_workload_identities;

fn client(context: &Context) -> Result<aws_sdk_bedrockagentcorecontrol::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockagentcorecontrol::Client>("aws_sdk_bedrockagentcorecontrol", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockagentcorecontrol::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockagentcorecontrol::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetAgentInsightStore" | "get_agent_insight_store" => true,
        "GetBrowser" | "get_browser" => true,
        "GetCodeInterpreter" | "get_code_interpreter" => true,
        "ListAgentInsightStores" | "list_agent_insight_stores" => true,
        "ListAgentRuntimeEndpoints" | "list_agent_runtime_endpoints" => true,
        "ListAgentRuntimes" | "list_agent_runtimes" => true,
        "ListApiKeyCredentialProviders" | "list_api_key_credential_providers" => true,
        "ListBrowserProfiles" | "list_browser_profiles" => true,
        "ListBrowsers" | "list_browsers" => true,
        "ListCapacityProviders" | "list_capacity_providers" => true,
        "ListCodeInterpreters" | "list_code_interpreters" => true,
        "ListConfigurationBundles" | "list_configuration_bundles" => true,
        "ListConsentPortals" | "list_consent_portals" => true,
        "ListDatasets" | "list_datasets" => true,
        "ListGatewayRateLimits" | "list_gateway_rate_limits" => true,
        "ListGatewayTargets" | "list_gateway_targets" => true,
        "ListGateways" | "list_gateways" => true,
        "ListHarnessEndpoints" | "list_harness_endpoints" => true,
        "ListHarnesses" | "list_harnesses" => true,
        "ListMemories" | "list_memories" => true,
        "ListOauth2CredentialProviders" | "list_oauth2_credential_providers" => true,
        "ListOnlineEvaluationConfigs" | "list_online_evaluation_configs" => true,
        "ListPaymentConnectors" | "list_payment_connectors" => true,
        "ListPaymentCredentialProviders" | "list_payment_credential_providers" => true,
        "ListPaymentManagers" | "list_payment_managers" => true,
        "ListPolicyEngineSummaries" | "list_policy_engine_summaries" => true,
        "ListPolicySummaries" | "list_policy_summaries" => true,
        "ListRegistries" | "list_registries" => true,
        "ListWorkloadIdentities" | "list_workload_identities" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAgentInsightStore" | "get_agent_insight_store" => op_get_agent_insight_store::invoke(context, input).await,
        "GetBrowser" | "get_browser" => op_get_browser::invoke(context, input).await,
        "GetCodeInterpreter" | "get_code_interpreter" => op_get_code_interpreter::invoke(context, input).await,
        "ListAgentInsightStores" | "list_agent_insight_stores" => op_list_agent_insight_stores::invoke(context, input).await,
        "ListAgentRuntimeEndpoints" | "list_agent_runtime_endpoints" => op_list_agent_runtime_endpoints::invoke(context, input).await,
        "ListAgentRuntimes" | "list_agent_runtimes" => op_list_agent_runtimes::invoke(context, input).await,
        "ListApiKeyCredentialProviders" | "list_api_key_credential_providers" => op_list_api_key_credential_providers::invoke(context, input).await,
        "ListBrowserProfiles" | "list_browser_profiles" => op_list_browser_profiles::invoke(context, input).await,
        "ListBrowsers" | "list_browsers" => op_list_browsers::invoke(context, input).await,
        "ListCapacityProviders" | "list_capacity_providers" => op_list_capacity_providers::invoke(context, input).await,
        "ListCodeInterpreters" | "list_code_interpreters" => op_list_code_interpreters::invoke(context, input).await,
        "ListConfigurationBundles" | "list_configuration_bundles" => op_list_configuration_bundles::invoke(context, input).await,
        "ListConsentPortals" | "list_consent_portals" => op_list_consent_portals::invoke(context, input).await,
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListGatewayRateLimits" | "list_gateway_rate_limits" => op_list_gateway_rate_limits::invoke(context, input).await,
        "ListGatewayTargets" | "list_gateway_targets" => op_list_gateway_targets::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListHarnessEndpoints" | "list_harness_endpoints" => op_list_harness_endpoints::invoke(context, input).await,
        "ListHarnesses" | "list_harnesses" => op_list_harnesses::invoke(context, input).await,
        "ListMemories" | "list_memories" => op_list_memories::invoke(context, input).await,
        "ListOauth2CredentialProviders" | "list_oauth2_credential_providers" => op_list_oauth2_credential_providers::invoke(context, input).await,
        "ListOnlineEvaluationConfigs" | "list_online_evaluation_configs" => op_list_online_evaluation_configs::invoke(context, input).await,
        "ListPaymentConnectors" | "list_payment_connectors" => op_list_payment_connectors::invoke(context, input).await,
        "ListPaymentCredentialProviders" | "list_payment_credential_providers" => op_list_payment_credential_providers::invoke(context, input).await,
        "ListPaymentManagers" | "list_payment_managers" => op_list_payment_managers::invoke(context, input).await,
        "ListPolicyEngineSummaries" | "list_policy_engine_summaries" => op_list_policy_engine_summaries::invoke(context, input).await,
        "ListPolicySummaries" | "list_policy_summaries" => op_list_policy_summaries::invoke(context, input).await,
        "ListRegistries" | "list_registries" => op_list_registries::invoke(context, input).await,
        "ListWorkloadIdentities" | "list_workload_identities" => op_list_workload_identities::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agentcore-control"))),
    }
}
