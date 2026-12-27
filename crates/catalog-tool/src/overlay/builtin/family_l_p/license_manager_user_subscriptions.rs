use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "license-manager-user-subscriptions", &[
    inventory!(Region "ListIdentityProviders", "IdentityProviderSummaries", Id::Arn("IdentityProviderArn"), Next,
        &["IdentityProviderArn", "Status", "OwnerAccountId"]),
    inventory!(Region "ListInstances", "InstanceSummaries", Id::Key(&["OwnerAccountId", "InstanceId"]), Next,
        &["OwnerAccountId", "InstanceId", "Status"]),
    inventory!(Region "ListLicenseServerEndpoints", "LicenseServerEndpoints", Id::Arn("LicenseServerEndpointArn"), Next,
    &[
        "LicenseServerEndpointArn", "IdentityProviderArn", "ServerType",
        "LicenseServerEndpointId", "LicenseServerEndpointProvisioningStatus",
    ]),
];
    deny(DenyReason::Mutating) => [
        AssociateUser, CreateLicenseServerEndpoint, DeleteLicenseServerEndpoint,
        DeregisterIdentityProvider, DisassociateUser, RegisterIdentityProvider,
        StartProductSubscription, StopProductSubscription, TagResource, UntagResource,
        UpdateIdentityProviderSettings,
    ],
    context("IdentityProvider") => [ListProductSubscriptions],
    context("ResourceArn") => [ListTagsForResource],
    context("InstanceId, IdentityProvider") => [ListUserAssociations],
}
