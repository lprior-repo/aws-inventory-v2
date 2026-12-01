use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route_53/op_get_dnssec.rs"]
mod op_get_dnssec;
#[path = "route_53/op_get_health_check.rs"]
mod op_get_health_check;
#[path = "route_53/op_get_hosted_zone.rs"]
mod op_get_hosted_zone;
#[path = "route_53/op_get_query_logging_config.rs"]
mod op_get_query_logging_config;
#[path = "route_53/op_get_reusable_delegation_set.rs"]
mod op_get_reusable_delegation_set;
#[path = "route_53/op_get_traffic_policy_instance.rs"]
mod op_get_traffic_policy_instance;
#[path = "route_53/op_list_cidr_collections.rs"]
mod op_list_cidr_collections;
#[path = "route_53/op_list_cidr_locations.rs"]
mod op_list_cidr_locations;
#[path = "route_53/op_list_health_checks.rs"]
mod op_list_health_checks;
#[path = "route_53/op_list_hosted_zones.rs"]
mod op_list_hosted_zones;
#[path = "route_53/op_list_hosted_zones_by_name.rs"]
mod op_list_hosted_zones_by_name;
#[path = "route_53/op_list_query_logging_configs.rs"]
mod op_list_query_logging_configs;
#[path = "route_53/op_list_reusable_delegation_sets.rs"]
mod op_list_reusable_delegation_sets;
#[path = "route_53/op_list_traffic_policies.rs"]
mod op_list_traffic_policies;
#[path = "route_53/op_list_traffic_policy_instances.rs"]
mod op_list_traffic_policy_instances;
#[path = "route_53/op_list_traffic_policy_instances_by_hosted_zone.rs"]
mod op_list_traffic_policy_instances_by_hosted_zone;
#[path = "route_53/op_list_traffic_policy_instances_by_policy.rs"]
mod op_list_traffic_policy_instances_by_policy;

fn client(context: &Context) -> Result<aws_sdk_route53::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53::Client>("aws_sdk_route53", context.max_body_bytes(), || {
        let config = aws_sdk_route53::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetDNSSEC" | "get_dnssec" => true,
        "GetHealthCheck" | "get_health_check" => true,
        "GetHostedZone" | "get_hosted_zone" => true,
        "GetQueryLoggingConfig" | "get_query_logging_config" => true,
        "GetReusableDelegationSet" | "get_reusable_delegation_set" => true,
        "GetTrafficPolicyInstance" | "get_traffic_policy_instance" => true,
        "ListCidrCollections" | "list_cidr_collections" => true,
        "ListCidrLocations" | "list_cidr_locations" => true,
        "ListHealthChecks" | "list_health_checks" => true,
        "ListHostedZones" | "list_hosted_zones" => true,
        "ListHostedZonesByName" | "list_hosted_zones_by_name" => true,
        "ListQueryLoggingConfigs" | "list_query_logging_configs" => true,
        "ListReusableDelegationSets" | "list_reusable_delegation_sets" => true,
        "ListTrafficPolicies" | "list_traffic_policies" => true,
        "ListTrafficPolicyInstances" | "list_traffic_policy_instances" => true,
        "ListTrafficPolicyInstancesByHostedZone" | "list_traffic_policy_instances_by_hosted_zone" => true,
        "ListTrafficPolicyInstancesByPolicy" | "list_traffic_policy_instances_by_policy" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDNSSEC" | "get_dnssec" => op_get_dnssec::invoke(context, input).await,
        "GetHealthCheck" | "get_health_check" => op_get_health_check::invoke(context, input).await,
        "GetHostedZone" | "get_hosted_zone" => op_get_hosted_zone::invoke(context, input).await,
        "GetQueryLoggingConfig" | "get_query_logging_config" => op_get_query_logging_config::invoke(context, input).await,
        "GetReusableDelegationSet" | "get_reusable_delegation_set" => op_get_reusable_delegation_set::invoke(context, input).await,
        "GetTrafficPolicyInstance" | "get_traffic_policy_instance" => op_get_traffic_policy_instance::invoke(context, input).await,
        "ListCidrCollections" | "list_cidr_collections" => op_list_cidr_collections::invoke(context, input).await,
        "ListCidrLocations" | "list_cidr_locations" => op_list_cidr_locations::invoke(context, input).await,
        "ListHealthChecks" | "list_health_checks" => op_list_health_checks::invoke(context, input).await,
        "ListHostedZones" | "list_hosted_zones" => op_list_hosted_zones::invoke(context, input).await,
        "ListHostedZonesByName" | "list_hosted_zones_by_name" => op_list_hosted_zones_by_name::invoke(context, input).await,
        "ListQueryLoggingConfigs" | "list_query_logging_configs" => op_list_query_logging_configs::invoke(context, input).await,
        "ListReusableDelegationSets" | "list_reusable_delegation_sets" => op_list_reusable_delegation_sets::invoke(context, input).await,
        "ListTrafficPolicies" | "list_traffic_policies" => op_list_traffic_policies::invoke(context, input).await,
        "ListTrafficPolicyInstances" | "list_traffic_policy_instances" => op_list_traffic_policy_instances::invoke(context, input).await,
        "ListTrafficPolicyInstancesByHostedZone" | "list_traffic_policy_instances_by_hosted_zone" => op_list_traffic_policy_instances_by_hosted_zone::invoke(context, input).await,
        "ListTrafficPolicyInstancesByPolicy" | "list_traffic_policy_instances_by_policy" => op_list_traffic_policy_instances_by_policy::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route-53"))),
    }
}
