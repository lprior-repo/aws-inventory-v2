use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "AssociateUser",
            "CreateLicenseServerEndpoint",
            "DeleteLicenseServerEndpoint",
            "DeregisterIdentityProvider",
            "DisassociateUser",
            "RegisterIdentityProvider",
            "StartProductSubscription",
            "StopProductSubscription",
            "TagResource",
            "UntagResource",
            "UpdateIdentityProviderSettings",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["ListProductSubscriptions"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (IdentityProvider); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListUserAssociations"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (InstanceId, IdentityProvider); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListIdentityProviders",
        "IdentityProviderSummaries",
        Id::Arn("IdentityProviderArn"),
        Some(("NextToken", "NextToken")),
        &["IdentityProviderArn", "Status", "OwnerAccountId"],
        None,
    ),
    Resource::regional_inventory(
        "ListInstances",
        "InstanceSummaries",
        Id::Key(&["OwnerAccountId", "InstanceId"]),
        Some(("NextToken", "NextToken")),
        &["OwnerAccountId", "InstanceId", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListLicenseServerEndpoints",
        "LicenseServerEndpoints",
        Id::Arn("LicenseServerEndpointArn"),
        Some(("NextToken", "NextToken")),
        &[
            "LicenseServerEndpointArn",
            "IdentityProviderArn",
            "ServerType",
            "LicenseServerEndpointId",
            "LicenseServerEndpointProvisioningStatus",
        ],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("license-manager-user-subscriptions", GROUPS, RESOURCES)
}
