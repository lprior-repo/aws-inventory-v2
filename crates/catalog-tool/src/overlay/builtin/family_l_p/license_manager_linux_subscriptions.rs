use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        DeregisterSubscriptionProvider, RegisterSubscriptionProvider, TagResource, UntagResource,
        UpdateServiceSettings,
    ],
    context("SubscriptionProviderArn") => [GetRegisteredSubscriptionProvider],
    summary => [GetServiceSettings],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListLinuxSubscriptionInstances", "Instances", Id::Key(&["AccountID", "Region", "InstanceID"]), Next,
        &["AccountID", "Region", "InstanceID", "AmiId", "InstanceType", "Status", "SubscriptionName"]),
    inventory!(Region "ListLinuxSubscriptions", "Subscriptions", Id::Key(&["Name", "Type"]), Next,
        &["Name", "Type"]),
    inventory!(Region "ListRegisteredSubscriptionProviders", "RegisteredSubscriptionProviders", Id::Arn("SubscriptionProviderArn"), Next,
        &["SubscriptionProviderArn", "SecretArn", "SubscriptionProviderStatus"]),
];

define_overlay!("license-manager-linux-subscriptions", GROUPS, RESOURCES);
