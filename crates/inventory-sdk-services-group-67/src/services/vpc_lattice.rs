use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "vpc_lattice/op_get_domain_verification.rs"]
mod op_get_domain_verification;
#[path = "vpc_lattice/op_get_resource_configuration.rs"]
mod op_get_resource_configuration;
#[path = "vpc_lattice/op_get_resource_gateway.rs"]
mod op_get_resource_gateway;
#[path = "vpc_lattice/op_get_service.rs"]
mod op_get_service;
#[path = "vpc_lattice/op_get_service_network.rs"]
mod op_get_service_network;
#[path = "vpc_lattice/op_get_service_network_resource_association.rs"]
mod op_get_service_network_resource_association;
#[path = "vpc_lattice/op_get_service_network_service_association.rs"]
mod op_get_service_network_service_association;
#[path = "vpc_lattice/op_get_service_network_vpc_association.rs"]
mod op_get_service_network_vpc_association;
#[path = "vpc_lattice/op_get_target_group.rs"]
mod op_get_target_group;
#[path = "vpc_lattice/op_list_access_log_subscriptions.rs"]
mod op_list_access_log_subscriptions;
#[path = "vpc_lattice/op_list_domain_verifications.rs"]
mod op_list_domain_verifications;
#[path = "vpc_lattice/op_list_listeners.rs"]
mod op_list_listeners;
#[path = "vpc_lattice/op_list_resource_configurations.rs"]
mod op_list_resource_configurations;
#[path = "vpc_lattice/op_list_resource_endpoint_associations.rs"]
mod op_list_resource_endpoint_associations;
#[path = "vpc_lattice/op_list_resource_gateways.rs"]
mod op_list_resource_gateways;
#[path = "vpc_lattice/op_list_rules.rs"]
mod op_list_rules;
#[path = "vpc_lattice/op_list_service_network_resource_associations.rs"]
mod op_list_service_network_resource_associations;
#[path = "vpc_lattice/op_list_service_network_service_associations.rs"]
mod op_list_service_network_service_associations;
#[path = "vpc_lattice/op_list_service_network_vpc_associations.rs"]
mod op_list_service_network_vpc_associations;
#[path = "vpc_lattice/op_list_service_network_vpc_endpoint_associations.rs"]
mod op_list_service_network_vpc_endpoint_associations;
#[path = "vpc_lattice/op_list_service_networks.rs"]
mod op_list_service_networks;
#[path = "vpc_lattice/op_list_services.rs"]
mod op_list_services;
#[path = "vpc_lattice/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "vpc_lattice/op_list_target_groups.rs"]
mod op_list_target_groups;
#[path = "vpc_lattice/op_list_targets.rs"]
mod op_list_targets;

fn client(context: &Context) -> Result<aws_sdk_vpclattice::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_vpclattice::Client>("aws_sdk_vpclattice", context.max_body_bytes(), || {
        let config = aws_sdk_vpclattice::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_vpclattice::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetDomainVerification" | "get_domain_verification" => true,
        "GetResourceConfiguration" | "get_resource_configuration" => true,
        "GetResourceGateway" | "get_resource_gateway" => true,
        "GetService" | "get_service" => true,
        "GetServiceNetwork" | "get_service_network" => true,
        "GetServiceNetworkResourceAssociation" | "get_service_network_resource_association" => true,
        "GetServiceNetworkServiceAssociation" | "get_service_network_service_association" => true,
        "GetServiceNetworkVpcAssociation" | "get_service_network_vpc_association" => true,
        "GetTargetGroup" | "get_target_group" => true,
        "ListAccessLogSubscriptions" | "list_access_log_subscriptions" => true,
        "ListDomainVerifications" | "list_domain_verifications" => true,
        "ListListeners" | "list_listeners" => true,
        "ListResourceConfigurations" | "list_resource_configurations" => true,
        "ListResourceEndpointAssociations" | "list_resource_endpoint_associations" => true,
        "ListResourceGateways" | "list_resource_gateways" => true,
        "ListRules" | "list_rules" => true,
        "ListServiceNetworkResourceAssociations" | "list_service_network_resource_associations" => true,
        "ListServiceNetworkServiceAssociations" | "list_service_network_service_associations" => true,
        "ListServiceNetworkVpcAssociations" | "list_service_network_vpc_associations" => true,
        "ListServiceNetworkVpcEndpointAssociations" | "list_service_network_vpc_endpoint_associations" => true,
        "ListServiceNetworks" | "list_service_networks" => true,
        "ListServices" | "list_services" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTargetGroups" | "list_target_groups" => true,
        "ListTargets" | "list_targets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDomainVerification" | "get_domain_verification" => op_get_domain_verification::invoke(context, input).await,
        "GetResourceConfiguration" | "get_resource_configuration" => op_get_resource_configuration::invoke(context, input).await,
        "GetResourceGateway" | "get_resource_gateway" => op_get_resource_gateway::invoke(context, input).await,
        "GetService" | "get_service" => op_get_service::invoke(context, input).await,
        "GetServiceNetwork" | "get_service_network" => op_get_service_network::invoke(context, input).await,
        "GetServiceNetworkResourceAssociation" | "get_service_network_resource_association" => op_get_service_network_resource_association::invoke(context, input).await,
        "GetServiceNetworkServiceAssociation" | "get_service_network_service_association" => op_get_service_network_service_association::invoke(context, input).await,
        "GetServiceNetworkVpcAssociation" | "get_service_network_vpc_association" => op_get_service_network_vpc_association::invoke(context, input).await,
        "GetTargetGroup" | "get_target_group" => op_get_target_group::invoke(context, input).await,
        "ListAccessLogSubscriptions" | "list_access_log_subscriptions" => op_list_access_log_subscriptions::invoke(context, input).await,
        "ListDomainVerifications" | "list_domain_verifications" => op_list_domain_verifications::invoke(context, input).await,
        "ListListeners" | "list_listeners" => op_list_listeners::invoke(context, input).await,
        "ListResourceConfigurations" | "list_resource_configurations" => op_list_resource_configurations::invoke(context, input).await,
        "ListResourceEndpointAssociations" | "list_resource_endpoint_associations" => op_list_resource_endpoint_associations::invoke(context, input).await,
        "ListResourceGateways" | "list_resource_gateways" => op_list_resource_gateways::invoke(context, input).await,
        "ListRules" | "list_rules" => op_list_rules::invoke(context, input).await,
        "ListServiceNetworkResourceAssociations" | "list_service_network_resource_associations" => op_list_service_network_resource_associations::invoke(context, input).await,
        "ListServiceNetworkServiceAssociations" | "list_service_network_service_associations" => op_list_service_network_service_associations::invoke(context, input).await,
        "ListServiceNetworkVpcAssociations" | "list_service_network_vpc_associations" => op_list_service_network_vpc_associations::invoke(context, input).await,
        "ListServiceNetworkVpcEndpointAssociations" | "list_service_network_vpc_endpoint_associations" => op_list_service_network_vpc_endpoint_associations::invoke(context, input).await,
        "ListServiceNetworks" | "list_service_networks" => op_list_service_networks::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTargetGroups" | "list_target_groups" => op_list_target_groups::invoke(context, input).await,
        "ListTargets" | "list_targets" => op_list_targets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "vpc-lattice"))),
    }
}
