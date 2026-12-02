use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetAgentInsightStore" | "get_agent_insight_store" | "GetBrowser" | "get_browser" | "GetCodeInterpreter" | "get_code_interpreter" | "ListAgentInsightStores" | "list_agent_insight_stores" | "ListAgentRuntimeEndpoints" | "list_agent_runtime_endpoints" | "ListAgentRuntimes" | "list_agent_runtimes" | "ListApiKeyCredentialProviders" | "list_api_key_credential_providers" | "ListBrowserProfiles" | "list_browser_profiles" | "ListBrowsers" | "list_browsers" | "ListCapacityProviders" | "list_capacity_providers" | "ListCodeInterpreters" | "list_code_interpreters" | "ListConfigurationBundles" | "list_configuration_bundles" | "ListConsentPortals" | "list_consent_portals" | "ListDatasets" | "list_datasets" | "ListGatewayRateLimits" | "list_gateway_rate_limits" | "ListGatewayTargets" | "list_gateway_targets" | "ListGateways" | "list_gateways" | "ListHarnessEndpoints" | "list_harness_endpoints" | "ListHarnesses" | "list_harnesses" | "ListMemories" | "list_memories" | "ListOauth2CredentialProviders" | "list_oauth2_credential_providers" | "ListOnlineEvaluationConfigs" | "list_online_evaluation_configs" | "ListPaymentConnectors" | "list_payment_connectors" | "ListPaymentCredentialProviders" | "list_payment_credential_providers" | "ListPaymentManagers" | "list_payment_managers" | "ListPolicyEngineSummaries" | "list_policy_engine_summaries" | "ListPolicySummaries" | "list_policy_summaries" | "ListRegistries" | "list_registries" | "ListWorkloadIdentities" | "list_workload_identities")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAgentInsightStore" | "get_agent_insight_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_agent_insight_store::invoke(context, input)); future.await }
        "GetBrowser" | "get_browser" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_browser::invoke(context, input)); future.await }
        "GetCodeInterpreter" | "get_code_interpreter" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_code_interpreter::invoke(context, input)); future.await }
        "ListAgentInsightStores" | "list_agent_insight_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_insight_stores::invoke(context, input)); future.await }
        "ListAgentRuntimeEndpoints" | "list_agent_runtime_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_runtime_endpoints::invoke(context, input)); future.await }
        "ListAgentRuntimes" | "list_agent_runtimes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_runtimes::invoke(context, input)); future.await }
        "ListApiKeyCredentialProviders" | "list_api_key_credential_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_api_key_credential_providers::invoke(context, input)); future.await }
        "ListBrowserProfiles" | "list_browser_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_browser_profiles::invoke(context, input)); future.await }
        "ListBrowsers" | "list_browsers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_browsers::invoke(context, input)); future.await }
        "ListCapacityProviders" | "list_capacity_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capacity_providers::invoke(context, input)); future.await }
        "ListCodeInterpreters" | "list_code_interpreters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_code_interpreters::invoke(context, input)); future.await }
        "ListConfigurationBundles" | "list_configuration_bundles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_bundles::invoke(context, input)); future.await }
        "ListConsentPortals" | "list_consent_portals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_consent_portals::invoke(context, input)); future.await }
        "ListDatasets" | "list_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datasets::invoke(context, input)); future.await }
        "ListGatewayRateLimits" | "list_gateway_rate_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_rate_limits::invoke(context, input)); future.await }
        "ListGatewayTargets" | "list_gateway_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_targets::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListHarnessEndpoints" | "list_harness_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_harness_endpoints::invoke(context, input)); future.await }
        "ListHarnesses" | "list_harnesses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_harnesses::invoke(context, input)); future.await }
        "ListMemories" | "list_memories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_memories::invoke(context, input)); future.await }
        "ListOauth2CredentialProviders" | "list_oauth2_credential_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_oauth2_credential_providers::invoke(context, input)); future.await }
        "ListOnlineEvaluationConfigs" | "list_online_evaluation_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_online_evaluation_configs::invoke(context, input)); future.await }
        "ListPaymentConnectors" | "list_payment_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_payment_connectors::invoke(context, input)); future.await }
        "ListPaymentCredentialProviders" | "list_payment_credential_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_payment_credential_providers::invoke(context, input)); future.await }
        "ListPaymentManagers" | "list_payment_managers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_payment_managers::invoke(context, input)); future.await }
        "ListPolicyEngineSummaries" | "list_policy_engine_summaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_engine_summaries::invoke(context, input)); future.await }
        "ListPolicySummaries" | "list_policy_summaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_summaries::invoke(context, input)); future.await }
        "ListRegistries" | "list_registries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_registries::invoke(context, input)); future.await }
        "ListWorkloadIdentities" | "list_workload_identities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workload_identities::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agentcore-control"))),
    }
}
