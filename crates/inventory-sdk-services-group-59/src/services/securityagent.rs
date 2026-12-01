use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "securityagent/op_list_agent_spaces.rs"]
mod op_list_agent_spaces;
#[path = "securityagent/op_list_applications.rs"]
mod op_list_applications;
#[path = "securityagent/op_list_integrations.rs"]
mod op_list_integrations;
#[path = "securityagent/op_list_private_connections.rs"]
mod op_list_private_connections;
#[path = "securityagent/op_list_security_requirement_packs.rs"]
mod op_list_security_requirement_packs;
#[path = "securityagent/op_list_target_domains.rs"]
mod op_list_target_domains;

fn client(context: &Context) -> Result<aws_sdk_securityagent::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_securityagent::Client>("aws_sdk_securityagent", context.max_body_bytes(), || {
        let config = aws_sdk_securityagent::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_securityagent::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAgentSpaces" | "list_agent_spaces" => true,
        "ListApplications" | "list_applications" => true,
        "ListIntegrations" | "list_integrations" => true,
        "ListPrivateConnections" | "list_private_connections" => true,
        "ListSecurityRequirementPacks" | "list_security_requirement_packs" => true,
        "ListTargetDomains" | "list_target_domains" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAgentSpaces" | "list_agent_spaces" => op_list_agent_spaces::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListIntegrations" | "list_integrations" => op_list_integrations::invoke(context, input).await,
        "ListPrivateConnections" | "list_private_connections" => op_list_private_connections::invoke(context, input).await,
        "ListSecurityRequirementPacks" | "list_security_requirement_packs" => op_list_security_requirement_packs::invoke(context, input).await,
        "ListTargetDomains" | "list_target_domains" => op_list_target_domains::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "securityagent"))),
    }
}
