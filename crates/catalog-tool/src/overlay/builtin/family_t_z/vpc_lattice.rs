use super::{reviewed, vpc_lattice_plans_1, vpc_lattice_plans_2, vpc_lattice_plans_3};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "vpc-lattice",
        vec![
            (
                "GetDomainVerification",
                vpc_lattice_plans_1::get_domain_verification()?,
            ),
            (
                "GetResourceConfiguration",
                vpc_lattice_plans_1::get_resource_configuration()?,
            ),
            (
                "GetResourceGateway",
                vpc_lattice_plans_1::get_resource_gateway()?,
            ),
            ("GetService", vpc_lattice_plans_1::get_service()?),
            (
                "GetServiceNetwork",
                vpc_lattice_plans_1::get_service_network()?,
            ),
            (
                "GetServiceNetworkResourceAssociation",
                vpc_lattice_plans_1::get_service_network_resource_association()?,
            ),
            (
                "GetServiceNetworkServiceAssociation",
                vpc_lattice_plans_1::get_service_network_service_association()?,
            ),
            (
                "GetServiceNetworkVpcAssociation",
                vpc_lattice_plans_1::get_service_network_vpc_association()?,
            ),
            ("GetTargetGroup", vpc_lattice_plans_1::get_target_group()?),
            (
                "ListDomainVerifications",
                vpc_lattice_plans_2::list_domain_verifications()?,
            ),
            ("ListListeners", vpc_lattice_plans_2::list_listeners()?),
            (
                "ListResourceConfigurations",
                vpc_lattice_plans_2::list_resource_configurations()?,
            ),
            (
                "ListResourceEndpointAssociations",
                vpc_lattice_plans_2::list_resource_endpoint_associations()?,
            ),
            (
                "ListResourceGateways",
                vpc_lattice_plans_2::list_resource_gateways()?,
            ),
            (
                "ListServiceNetworkResourceAssociations",
                vpc_lattice_plans_2::list_service_network_resource_associations()?,
            ),
            (
                "ListServiceNetworks",
                vpc_lattice_plans_2::list_service_networks()?,
            ),
            (
                "ListServiceNetworkServiceAssociations",
                vpc_lattice_plans_2::list_service_network_service_associations()?,
            ),
            (
                "ListServiceNetworkVpcAssociations",
                vpc_lattice_plans_2::list_service_network_vpc_associations()?,
            ),
            (
                "ListServiceNetworkVpcEndpointAssociations",
                vpc_lattice_plans_2::list_service_network_vpc_endpoint_associations()?,
            ),
            ("ListServices", vpc_lattice_plans_2::list_services()?),
            (
                "ListTargetGroups",
                vpc_lattice_plans_3::list_target_groups()?,
            ),
        ],
        &[(
            DenyReason::Mutating,
            &[
                "BatchUpdateRule",
                "CreateAccessLogSubscription",
                "CreateListener",
                "CreateResourceConfiguration",
                "CreateResourceGateway",
                "CreateRule",
                "CreateService",
                "CreateServiceNetwork",
                "CreateServiceNetworkResourceAssociation",
                "CreateServiceNetworkServiceAssociation",
                "CreateServiceNetworkVpcAssociation",
                "CreateTargetGroup",
                "DeleteAccessLogSubscription",
                "DeleteAuthPolicy",
                "DeleteDomainVerification",
                "DeleteListener",
                "DeleteResourceConfiguration",
                "DeleteResourceEndpointAssociation",
                "DeleteResourceGateway",
                "DeleteResourcePolicy",
                "DeleteRule",
                "DeleteService",
                "DeleteServiceNetwork",
                "DeleteServiceNetworkResourceAssociation",
                "DeleteServiceNetworkServiceAssociation",
                "DeleteServiceNetworkVpcAssociation",
                "DeleteTargetGroup",
                "DeregisterTargets",
                "PutAuthPolicy",
                "PutResourcePolicy",
                "RegisterTargets",
                "StartDomainVerification",
                "TagResource",
                "UntagResource",
                "UpdateAccessLogSubscription",
                "UpdateListener",
                "UpdateResourceConfiguration",
                "UpdateResourceGateway",
                "UpdateRule",
                "UpdateService",
                "UpdateServiceNetwork",
                "UpdateServiceNetworkVpcAssociation",
                "UpdateTargetGroup",
            ],
        )],
        &[
            (
                "Missing executable inventory binding for accessLogSubscriptionIdentifier: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetAccessLogSubscription"],
            ),
            (
                "Missing executable inventory binding for resourceIdentifier: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetAuthPolicy", "ListAccessLogSubscriptions"],
            ),
            (
                "Missing executable inventory binding for serviceIdentifier, listenerIdentifier: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetListener", "ListRules"],
            ),
            (
                "Missing executable inventory binding for resourceArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetResourcePolicy"],
            ),
            (
                "Missing executable inventory binding for serviceIdentifier, listenerIdentifier, ruleIdentifier: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetRule"],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &["ListTagsForResource"],
            ),
            (
                "Missing executable inventory binding for targetGroupIdentifier: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListTargets"],
            ),
        ],
    )
}
