use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetDeployment" | "get_deployment" | "GetPolicy" | "get_policy" | "GetRule" | "get_rule" | "GetScope" | "get_scope" | "ListDeployments" | "list_deployments" | "ListPolicies" | "list_policies" | "ListRules" | "list_rules" | "ListScopes" | "list_scopes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDeployment" | "get_deployment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_deployment::invoke(context, input)); future.await }
        "GetPolicy" | "get_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_policy::invoke(context, input)); future.await }
        "GetRule" | "get_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rule::invoke(context, input)); future.await }
        "GetScope" | "get_scope" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_scope::invoke(context, input)); future.await }
        "ListDeployments" | "list_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_deployments::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        "ListScopes" | "list_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scopes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "network-security-manager"))),
    }
}
