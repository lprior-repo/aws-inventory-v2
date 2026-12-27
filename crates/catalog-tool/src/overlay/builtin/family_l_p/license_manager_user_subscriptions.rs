use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AssociateUser,
            CreateLicenseServerEndpoint,
            DeleteLicenseServerEndpoint,
            DeregisterIdentityProvider,
            DisassociateUser,
            RegisterIdentityProvider,
            StartProductSubscription,
            StopProductSubscription,
            TagResource,
            UntagResource,
            UpdateIdentityProviderSettings
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![ListProductSubscriptions], "IdentityProvider"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
    Group::context(ops![ListUserAssociations], "InstanceId, IdentityProvider"),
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

define_overlay!("license-manager-user-subscriptions", GROUPS, RESOURCES);
