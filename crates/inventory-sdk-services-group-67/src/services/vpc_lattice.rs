use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetDomainVerification" | "get_domain_verification" | "GetResourceConfiguration" | "get_resource_configuration" | "GetResourceGateway" | "get_resource_gateway" | "GetService" | "get_service" | "GetServiceNetwork" | "get_service_network" | "GetServiceNetworkResourceAssociation" | "get_service_network_resource_association" | "GetServiceNetworkServiceAssociation" | "get_service_network_service_association" | "GetServiceNetworkVpcAssociation" | "get_service_network_vpc_association" | "GetTargetGroup" | "get_target_group" | "ListAccessLogSubscriptions" | "list_access_log_subscriptions" | "ListDomainVerifications" | "list_domain_verifications" | "ListListeners" | "list_listeners" | "ListResourceConfigurations" | "list_resource_configurations" | "ListResourceEndpointAssociations" | "list_resource_endpoint_associations" | "ListResourceGateways" | "list_resource_gateways" | "ListRules" | "list_rules" | "ListServiceNetworkResourceAssociations" | "list_service_network_resource_associations" | "ListServiceNetworkServiceAssociations" | "list_service_network_service_associations" | "ListServiceNetworkVpcAssociations" | "list_service_network_vpc_associations" | "ListServiceNetworkVpcEndpointAssociations" | "list_service_network_vpc_endpoint_associations" | "ListServiceNetworks" | "list_service_networks" | "ListServices" | "list_services" | "ListTagsForResource" | "list_tags_for_resource" | "ListTargetGroups" | "list_target_groups" | "ListTargets" | "list_targets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDomainVerification" | "get_domain_verification" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_verification::invoke(context, input)); future.await }
        "GetResourceConfiguration" | "get_resource_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_resource_configuration::invoke(context, input)); future.await }
        "GetResourceGateway" | "get_resource_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_resource_gateway::invoke(context, input)); future.await }
        "GetService" | "get_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service::invoke(context, input)); future.await }
        "GetServiceNetwork" | "get_service_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service_network::invoke(context, input)); future.await }
        "GetServiceNetworkResourceAssociation" | "get_service_network_resource_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service_network_resource_association::invoke(context, input)); future.await }
        "GetServiceNetworkServiceAssociation" | "get_service_network_service_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service_network_service_association::invoke(context, input)); future.await }
        "GetServiceNetworkVpcAssociation" | "get_service_network_vpc_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service_network_vpc_association::invoke(context, input)); future.await }
        "GetTargetGroup" | "get_target_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_target_group::invoke(context, input)); future.await }
        "ListAccessLogSubscriptions" | "list_access_log_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_log_subscriptions::invoke(context, input)); future.await }
        "ListDomainVerifications" | "list_domain_verifications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domain_verifications::invoke(context, input)); future.await }
        "ListListeners" | "list_listeners" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_listeners::invoke(context, input)); future.await }
        "ListResourceConfigurations" | "list_resource_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_configurations::invoke(context, input)); future.await }
        "ListResourceEndpointAssociations" | "list_resource_endpoint_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_endpoint_associations::invoke(context, input)); future.await }
        "ListResourceGateways" | "list_resource_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_gateways::invoke(context, input)); future.await }
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        "ListServiceNetworkResourceAssociations" | "list_service_network_resource_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_network_resource_associations::invoke(context, input)); future.await }
        "ListServiceNetworkServiceAssociations" | "list_service_network_service_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_network_service_associations::invoke(context, input)); future.await }
        "ListServiceNetworkVpcAssociations" | "list_service_network_vpc_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_network_vpc_associations::invoke(context, input)); future.await }
        "ListServiceNetworkVpcEndpointAssociations" | "list_service_network_vpc_endpoint_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_network_vpc_endpoint_associations::invoke(context, input)); future.await }
        "ListServiceNetworks" | "list_service_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_networks::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTargetGroups" | "list_target_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_target_groups::invoke(context, input)); future.await }
        "ListTargets" | "list_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_targets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "vpc-lattice"))),
    }
}
