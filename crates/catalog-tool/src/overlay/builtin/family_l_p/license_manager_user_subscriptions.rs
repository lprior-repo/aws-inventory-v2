use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AssociateUser, CreateLicenseServerEndpoint, DeleteLicenseServerEndpoint,
        DeregisterIdentityProvider, DisassociateUser, RegisterIdentityProvider,
        StartProductSubscription, StopProductSubscription, TagResource, UntagResource,
        UpdateIdentityProviderSettings,
    ],
    context("IdentityProvider") => [ListProductSubscriptions],
    context("ResourceArn") => [ListTagsForResource],
    context("InstanceId, IdentityProvider") => [ListUserAssociations],
};

const RESOURCES: &[Resource] = &[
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

define_overlay!("license-manager-user-subscriptions", GROUPS, RESOURCES);
