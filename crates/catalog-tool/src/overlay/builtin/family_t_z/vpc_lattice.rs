use super::{Policy, reviewed, vpc_lattice_plans_1, vpc_lattice_plans_2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "vpc-lattice",
        vpc_lattice_plans_1::operations()
            .chain(vpc_lattice_plans_2::operations())
            .collect::<Result<Vec<_>, _>>()?,
        &[
            (
                "BatchUpdateRule CreateAccessLogSubscription CreateListener CreateResourceConfiguration CreateResourceGateway CreateRule CreateService CreateServiceNetwork CreateServiceNetworkResourceAssociation CreateServiceNetworkServiceAssociation CreateServiceNetworkVpcAssociation CreateTargetGroup DeleteAccessLogSubscription DeleteAuthPolicy DeleteDomainVerification DeleteListener DeleteResourceConfiguration DeleteResourceEndpointAssociation DeleteResourceGateway DeleteResourcePolicy DeleteRule DeleteService DeleteServiceNetwork DeleteServiceNetworkResourceAssociation DeleteServiceNetworkServiceAssociation DeleteServiceNetworkVpcAssociation DeleteTargetGroup DeregisterTargets PutAuthPolicy PutResourcePolicy RegisterTargets StartDomainVerification TagResource UntagResource UpdateAccessLogSubscription UpdateListener UpdateResourceConfiguration UpdateResourceGateway UpdateRule UpdateService UpdateServiceNetwork UpdateServiceNetworkVpcAssociation UpdateTargetGroup",
                Policy::Mutating,
            ),
            (
                "GetAccessLogSubscription",
                Policy::Missing("accessLogSubscriptionIdentifier"),
            ),
            (
                "GetAuthPolicy ListAccessLogSubscriptions",
                Policy::Missing("resourceIdentifier"),
            ),
            (
                "GetListener ListRules",
                Policy::Missing("serviceIdentifier, listenerIdentifier"),
            ),
            ("GetResourcePolicy", Policy::Missing("resourceArn")),
            (
                "GetRule",
                Policy::Missing("serviceIdentifier, listenerIdentifier, ruleIdentifier"),
            ),
            ("ListTagsForResource", Policy::TagOnly),
            ("ListTargets", Policy::Missing("targetGroupIdentifier")),
        ],
    )
}
