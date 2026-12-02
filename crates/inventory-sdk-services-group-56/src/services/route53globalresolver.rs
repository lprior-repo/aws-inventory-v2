use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "route53globalresolver/op_list_access_sources.rs"]
mod op_list_access_sources;
#[path = "route53globalresolver/op_list_dns_views.rs"]
mod op_list_dns_views;
#[path = "route53globalresolver/op_list_firewall_domain_lists.rs"]
mod op_list_firewall_domain_lists;
#[path = "route53globalresolver/op_list_firewall_rules.rs"]
mod op_list_firewall_rules;
#[path = "route53globalresolver/op_list_global_resolvers.rs"]
mod op_list_global_resolvers;
#[path = "route53globalresolver/op_list_hosted_zone_associations.rs"]
mod op_list_hosted_zone_associations;

fn client(context: &Context) -> Result<aws_sdk_route53globalresolver::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53globalresolver::Client>("aws_sdk_route53globalresolver", context.max_body_bytes(), || {
        let config = aws_sdk_route53globalresolver::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53globalresolver::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAccessSources" | "list_access_sources" | "ListDNSViews" | "list_dns_views" | "ListFirewallDomainLists" | "list_firewall_domain_lists" | "ListFirewallRules" | "list_firewall_rules" | "ListGlobalResolvers" | "list_global_resolvers" | "ListHostedZoneAssociations" | "list_hosted_zone_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessSources" | "list_access_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_sources::invoke(context, input)); future.await }
        "ListDNSViews" | "list_dns_views" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dns_views::invoke(context, input)); future.await }
        "ListFirewallDomainLists" | "list_firewall_domain_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_domain_lists::invoke(context, input)); future.await }
        "ListFirewallRules" | "list_firewall_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_firewall_rules::invoke(context, input)); future.await }
        "ListGlobalResolvers" | "list_global_resolvers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_global_resolvers::invoke(context, input)); future.await }
        "ListHostedZoneAssociations" | "list_hosted_zone_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hosted_zone_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53globalresolver"))),
    }
}
