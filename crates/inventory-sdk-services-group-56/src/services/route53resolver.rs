use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_firewall_configs;
mod op_list_firewall_domain_lists;
mod op_list_firewall_rule_group_associations;
mod op_list_firewall_rule_groups;
mod op_list_outpost_resolvers;
mod op_list_resolver_configs;
mod op_list_resolver_dnssec_configs;
mod op_list_resolver_endpoints;
mod op_list_resolver_query_log_config_associations;
mod op_list_resolver_query_log_configs;
mod op_list_resolver_rule_associations;
mod op_list_resolver_rules;
mod op_list_tags_for_resource;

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
    matches!(operation, "ListFirewallConfigs" | "list_firewall_configs" | "ListFirewallDomainLists" | "list_firewall_domain_lists" | "ListFirewallRuleGroupAssociations" | "list_firewall_rule_group_associations" | "ListFirewallRuleGroups" | "list_firewall_rule_groups" | "ListOutpostResolvers" | "list_outpost_resolvers" | "ListResolverConfigs" | "list_resolver_configs" | "ListResolverDnssecConfigs" | "list_resolver_dnssec_configs" | "ListResolverEndpoints" | "list_resolver_endpoints" | "ListResolverQueryLogConfigAssociations" | "list_resolver_query_log_config_associations" | "ListResolverQueryLogConfigs" | "list_resolver_query_log_configs" | "ListResolverRuleAssociations" | "list_resolver_rule_associations" | "ListResolverRules" | "list_resolver_rules" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListFirewallConfigs" | "list_firewall_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_configs::invoke(context, input)); future.await }
        "ListFirewallDomainLists" | "list_firewall_domain_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_domain_lists::invoke(context, input)); future.await }
        "ListFirewallRuleGroupAssociations" | "list_firewall_rule_group_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_rule_group_associations::invoke(context, input)); future.await }
        "ListFirewallRuleGroups" | "list_firewall_rule_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_rule_groups::invoke(context, input)); future.await }
        "ListOutpostResolvers" | "list_outpost_resolvers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_outpost_resolvers::invoke(context, input)); future.await }
        "ListResolverConfigs" | "list_resolver_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_configs::invoke(context, input)); future.await }
        "ListResolverDnssecConfigs" | "list_resolver_dnssec_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_dnssec_configs::invoke(context, input)); future.await }
        "ListResolverEndpoints" | "list_resolver_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_endpoints::invoke(context, input)); future.await }
        "ListResolverQueryLogConfigAssociations" | "list_resolver_query_log_config_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_query_log_config_associations::invoke(context, input)); future.await }
        "ListResolverQueryLogConfigs" | "list_resolver_query_log_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_query_log_configs::invoke(context, input)); future.await }
        "ListResolverRuleAssociations" | "list_resolver_rule_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_rule_associations::invoke(context, input)); future.await }
        "ListResolverRules" | "list_resolver_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolver_rules::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53resolver"))),
    }
}
