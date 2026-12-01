use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route53resolver/op_list_firewall_configs.rs"]
mod op_list_firewall_configs;
#[path = "route53resolver/op_list_firewall_domain_lists.rs"]
mod op_list_firewall_domain_lists;
#[path = "route53resolver/op_list_firewall_rule_group_associations.rs"]
mod op_list_firewall_rule_group_associations;
#[path = "route53resolver/op_list_firewall_rule_groups.rs"]
mod op_list_firewall_rule_groups;
#[path = "route53resolver/op_list_outpost_resolvers.rs"]
mod op_list_outpost_resolvers;
#[path = "route53resolver/op_list_resolver_configs.rs"]
mod op_list_resolver_configs;
#[path = "route53resolver/op_list_resolver_dnssec_configs.rs"]
mod op_list_resolver_dnssec_configs;
#[path = "route53resolver/op_list_resolver_endpoints.rs"]
mod op_list_resolver_endpoints;
#[path = "route53resolver/op_list_resolver_query_log_config_associations.rs"]
mod op_list_resolver_query_log_config_associations;
#[path = "route53resolver/op_list_resolver_query_log_configs.rs"]
mod op_list_resolver_query_log_configs;
#[path = "route53resolver/op_list_resolver_rule_associations.rs"]
mod op_list_resolver_rule_associations;
#[path = "route53resolver/op_list_resolver_rules.rs"]
mod op_list_resolver_rules;
#[path = "route53resolver/op_list_tags_for_resource.rs"]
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
    match operation {
        "ListFirewallConfigs" | "list_firewall_configs" => true,
        "ListFirewallDomainLists" | "list_firewall_domain_lists" => true,
        "ListFirewallRuleGroupAssociations" | "list_firewall_rule_group_associations" => true,
        "ListFirewallRuleGroups" | "list_firewall_rule_groups" => true,
        "ListOutpostResolvers" | "list_outpost_resolvers" => true,
        "ListResolverConfigs" | "list_resolver_configs" => true,
        "ListResolverDnssecConfigs" | "list_resolver_dnssec_configs" => true,
        "ListResolverEndpoints" | "list_resolver_endpoints" => true,
        "ListResolverQueryLogConfigAssociations" | "list_resolver_query_log_config_associations" => true,
        "ListResolverQueryLogConfigs" | "list_resolver_query_log_configs" => true,
        "ListResolverRuleAssociations" | "list_resolver_rule_associations" => true,
        "ListResolverRules" | "list_resolver_rules" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListFirewallConfigs" | "list_firewall_configs" => op_list_firewall_configs::invoke(context, input).await,
        "ListFirewallDomainLists" | "list_firewall_domain_lists" => op_list_firewall_domain_lists::invoke(context, input).await,
        "ListFirewallRuleGroupAssociations" | "list_firewall_rule_group_associations" => op_list_firewall_rule_group_associations::invoke(context, input).await,
        "ListFirewallRuleGroups" | "list_firewall_rule_groups" => op_list_firewall_rule_groups::invoke(context, input).await,
        "ListOutpostResolvers" | "list_outpost_resolvers" => op_list_outpost_resolvers::invoke(context, input).await,
        "ListResolverConfigs" | "list_resolver_configs" => op_list_resolver_configs::invoke(context, input).await,
        "ListResolverDnssecConfigs" | "list_resolver_dnssec_configs" => op_list_resolver_dnssec_configs::invoke(context, input).await,
        "ListResolverEndpoints" | "list_resolver_endpoints" => op_list_resolver_endpoints::invoke(context, input).await,
        "ListResolverQueryLogConfigAssociations" | "list_resolver_query_log_config_associations" => op_list_resolver_query_log_config_associations::invoke(context, input).await,
        "ListResolverQueryLogConfigs" | "list_resolver_query_log_configs" => op_list_resolver_query_log_configs::invoke(context, input).await,
        "ListResolverRuleAssociations" | "list_resolver_rule_associations" => op_list_resolver_rule_associations::invoke(context, input).await,
        "ListResolverRules" | "list_resolver_rules" => op_list_resolver_rules::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53resolver"))),
    }
}
