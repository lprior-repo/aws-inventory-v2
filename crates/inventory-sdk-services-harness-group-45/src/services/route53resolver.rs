use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "AssociateFirewallRuleGroup" | "associate_firewall_rule_group" | "AssociateResolverQueryLogConfig" | "associate_resolver_query_log_config" | "AssociateResolverRule" | "associate_resolver_rule" | "CreateFirewallDomainList" | "create_firewall_domain_list" | "CreateFirewallRuleGroup" | "create_firewall_rule_group" | "CreateOutpostResolver" | "create_outpost_resolver" | "CreateResolverEndpoint" | "create_resolver_endpoint" | "CreateResolverQueryLogConfig" | "create_resolver_query_log_config" | "CreateResolverRule" | "create_resolver_rule" | "UpdateResolverDnssecConfig" | "update_resolver_dnssec_config")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateFirewallRuleGroup" | "associate_firewall_rule_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_firewall_rule_group::invoke(context, input)); future.await }
        "AssociateResolverQueryLogConfig" | "associate_resolver_query_log_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_resolver_query_log_config::invoke(context, input)); future.await }
        "AssociateResolverRule" | "associate_resolver_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_resolver_rule::invoke(context, input)); future.await }
        "CreateFirewallDomainList" | "create_firewall_domain_list" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_firewall_domain_list::invoke(context, input)); future.await }
        "CreateFirewallRuleGroup" | "create_firewall_rule_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_firewall_rule_group::invoke(context, input)); future.await }
        "CreateOutpostResolver" | "create_outpost_resolver" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_outpost_resolver::invoke(context, input)); future.await }
        "CreateResolverEndpoint" | "create_resolver_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resolver_endpoint::invoke(context, input)); future.await }
        "CreateResolverQueryLogConfig" | "create_resolver_query_log_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resolver_query_log_config::invoke(context, input)); future.await }
        "CreateResolverRule" | "create_resolver_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resolver_rule::invoke(context, input)); future.await }
        "UpdateResolverDnssecConfig" | "update_resolver_dnssec_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_resolver_dnssec_config::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53resolver"))),
    }
}
