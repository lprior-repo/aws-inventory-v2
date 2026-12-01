use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "network_firewall/op_list_container_associations.rs"]
mod op_list_container_associations;
#[path = "network_firewall/op_list_firewall_policies.rs"]
mod op_list_firewall_policies;
#[path = "network_firewall/op_list_firewall_policies_v2.rs"]
mod op_list_firewall_policies_v2;
#[path = "network_firewall/op_list_firewalls.rs"]
mod op_list_firewalls;
#[path = "network_firewall/op_list_rule_groups.rs"]
mod op_list_rule_groups;
#[path = "network_firewall/op_list_tls_inspection_configurations.rs"]
mod op_list_tls_inspection_configurations;
#[path = "network_firewall/op_list_vpc_endpoint_associations.rs"]
mod op_list_vpc_endpoint_associations;

fn client(context: &Context) -> Result<aws_sdk_networkfirewall::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_networkfirewall::Client>("aws_sdk_networkfirewall", context.max_body_bytes(), || {
        let config = aws_sdk_networkfirewall::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_networkfirewall::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListContainerAssociations" | "list_container_associations" => true,
        "ListFirewallPolicies" | "list_firewall_policies" => true,
        "ListFirewallPoliciesV2" | "list_firewall_policies_v2" => true,
        "ListFirewalls" | "list_firewalls" => true,
        "ListRuleGroups" | "list_rule_groups" => true,
        "ListTLSInspectionConfigurations" | "list_tls_inspection_configurations" => true,
        "ListVpcEndpointAssociations" | "list_vpc_endpoint_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListContainerAssociations" | "list_container_associations" => op_list_container_associations::invoke(context, input).await,
        "ListFirewallPolicies" | "list_firewall_policies" => op_list_firewall_policies::invoke(context, input).await,
        "ListFirewallPoliciesV2" | "list_firewall_policies_v2" => op_list_firewall_policies_v2::invoke(context, input).await,
        "ListFirewalls" | "list_firewalls" => op_list_firewalls::invoke(context, input).await,
        "ListRuleGroups" | "list_rule_groups" => op_list_rule_groups::invoke(context, input).await,
        "ListTLSInspectionConfigurations" | "list_tls_inspection_configurations" => op_list_tls_inspection_configurations::invoke(context, input).await,
        "ListVpcEndpointAssociations" | "list_vpc_endpoint_associations" => op_list_vpc_endpoint_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "network-firewall"))),
    }
}
