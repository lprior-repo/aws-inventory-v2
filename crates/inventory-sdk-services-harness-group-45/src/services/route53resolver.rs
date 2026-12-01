use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route53resolver/op_associate_firewall_rule_group.rs"]
mod op_associate_firewall_rule_group;
#[path = "route53resolver/op_associate_resolver_query_log_config.rs"]
mod op_associate_resolver_query_log_config;
#[path = "route53resolver/op_associate_resolver_rule.rs"]
mod op_associate_resolver_rule;
#[path = "route53resolver/op_create_firewall_domain_list.rs"]
mod op_create_firewall_domain_list;
#[path = "route53resolver/op_create_firewall_rule_group.rs"]
mod op_create_firewall_rule_group;
#[path = "route53resolver/op_create_outpost_resolver.rs"]
mod op_create_outpost_resolver;
#[path = "route53resolver/op_create_resolver_endpoint.rs"]
mod op_create_resolver_endpoint;
#[path = "route53resolver/op_create_resolver_query_log_config.rs"]
mod op_create_resolver_query_log_config;
#[path = "route53resolver/op_create_resolver_rule.rs"]
mod op_create_resolver_rule;
#[path = "route53resolver/op_update_resolver_dnssec_config.rs"]
mod op_update_resolver_dnssec_config;

fn client(context: &Context) -> Result<aws_sdk_route53resolver::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53resolver::Client>("aws_sdk_route53resolver", context.max_body_bytes(), || {
        let config = aws_sdk_route53resolver::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53resolver::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "AssociateFirewallRuleGroup" | "associate_firewall_rule_group" => true,
        "AssociateResolverQueryLogConfig" | "associate_resolver_query_log_config" => true,
        "AssociateResolverRule" | "associate_resolver_rule" => true,
        "CreateFirewallDomainList" | "create_firewall_domain_list" => true,
        "CreateFirewallRuleGroup" | "create_firewall_rule_group" => true,
        "CreateOutpostResolver" | "create_outpost_resolver" => true,
        "CreateResolverEndpoint" | "create_resolver_endpoint" => true,
        "CreateResolverQueryLogConfig" | "create_resolver_query_log_config" => true,
        "CreateResolverRule" | "create_resolver_rule" => true,
        "UpdateResolverDnssecConfig" | "update_resolver_dnssec_config" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateFirewallRuleGroup" | "associate_firewall_rule_group" => op_associate_firewall_rule_group::invoke(context, input).await,
        "AssociateResolverQueryLogConfig" | "associate_resolver_query_log_config" => op_associate_resolver_query_log_config::invoke(context, input).await,
        "AssociateResolverRule" | "associate_resolver_rule" => op_associate_resolver_rule::invoke(context, input).await,
        "CreateFirewallDomainList" | "create_firewall_domain_list" => op_create_firewall_domain_list::invoke(context, input).await,
        "CreateFirewallRuleGroup" | "create_firewall_rule_group" => op_create_firewall_rule_group::invoke(context, input).await,
        "CreateOutpostResolver" | "create_outpost_resolver" => op_create_outpost_resolver::invoke(context, input).await,
        "CreateResolverEndpoint" | "create_resolver_endpoint" => op_create_resolver_endpoint::invoke(context, input).await,
        "CreateResolverQueryLogConfig" | "create_resolver_query_log_config" => op_create_resolver_query_log_config::invoke(context, input).await,
        "CreateResolverRule" | "create_resolver_rule" => op_create_resolver_rule::invoke(context, input).await,
        "UpdateResolverDnssecConfig" | "update_resolver_dnssec_config" => op_update_resolver_dnssec_config::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53resolver"))),
    }
}
