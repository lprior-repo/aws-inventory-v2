use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "network_security_manager/op_get_deployment.rs"]
mod op_get_deployment;
#[path = "network_security_manager/op_get_policy.rs"]
mod op_get_policy;
#[path = "network_security_manager/op_get_rule.rs"]
mod op_get_rule;
#[path = "network_security_manager/op_get_scope.rs"]
mod op_get_scope;
#[path = "network_security_manager/op_list_deployments.rs"]
mod op_list_deployments;
#[path = "network_security_manager/op_list_policies.rs"]
mod op_list_policies;
#[path = "network_security_manager/op_list_rules.rs"]
mod op_list_rules;
#[path = "network_security_manager/op_list_scopes.rs"]
mod op_list_scopes;

fn client(context: &Context) -> Result<aws_sdk_networksecuritymanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_networksecuritymanager::Client>("aws_sdk_networksecuritymanager", context.max_body_bytes(), || {
        let config = aws_sdk_networksecuritymanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_networksecuritymanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetDeployment" | "get_deployment" => true,
        "GetPolicy" | "get_policy" => true,
        "GetRule" | "get_rule" => true,
        "GetScope" | "get_scope" => true,
        "ListDeployments" | "list_deployments" => true,
        "ListPolicies" | "list_policies" => true,
        "ListRules" | "list_rules" => true,
        "ListScopes" | "list_scopes" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDeployment" | "get_deployment" => op_get_deployment::invoke(context, input).await,
        "GetPolicy" | "get_policy" => op_get_policy::invoke(context, input).await,
        "GetRule" | "get_rule" => op_get_rule::invoke(context, input).await,
        "GetScope" | "get_scope" => op_get_scope::invoke(context, input).await,
        "ListDeployments" | "list_deployments" => op_list_deployments::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListRules" | "list_rules" => op_list_rules::invoke(context, input).await,
        "ListScopes" | "list_scopes" => op_list_scopes::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "network-security-manager"))),
    }
}
