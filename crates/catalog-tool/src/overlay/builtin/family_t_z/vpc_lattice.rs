use super::{reviewed, vpc_lattice_plans_1, vpc_lattice_plans_2};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "vpc-lattice",
        vpc_lattice_plans_1::operations()
            .chain(vpc_lattice_plans_2::operations())
            .collect::<Result<Vec<_>, _>>()?,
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
