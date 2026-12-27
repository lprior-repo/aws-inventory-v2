use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::context(&["ListProductSubscriptions"], "IdentityProvider"),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
    Group::context(&["ListUserAssociations"], "InstanceId, IdentityProvider"),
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
