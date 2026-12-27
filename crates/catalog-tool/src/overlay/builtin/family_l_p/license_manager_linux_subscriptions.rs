use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "license-manager-linux-subscriptions", &[
    inventory!(Region "ListLinuxSubscriptionInstances", "Instances", Id::Key(&["AccountID", "Region", "InstanceID"]), Next,
        &["AccountID", "Region", "InstanceID", "AmiId", "InstanceType", "Status", "SubscriptionName"]),
    inventory!(Region "ListLinuxSubscriptions", "Subscriptions", Id::Key(&["Name", "Type"]), Next,
        &["Name", "Type"]),
    inventory!(Region "ListRegisteredSubscriptionProviders", "RegisteredSubscriptionProviders", Id::Arn("SubscriptionProviderArn"), Next,
        &["SubscriptionProviderArn", "SecretArn", "SubscriptionProviderStatus"]),
];
    deny(DenyReason::Mutating) => [
        DeregisterSubscriptionProvider, RegisterSubscriptionProvider, TagResource, UntagResource,
        UpdateServiceSettings,
    ],
    context("SubscriptionProviderArn") => [GetRegisteredSubscriptionProvider],
    summary => [GetServiceSettings],
    context("resourceArn") => [ListTagsForResource],
}
