use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "DeregisterSubscriptionProvider",
            "RegisterSubscriptionProvider",
            "TagResource",
            "UntagResource",
            "UpdateServiceSettings",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetRegisteredSubscriptionProvider"],
        "SubscriptionProviderArn",
    ),
    Group::summary(&["GetServiceSettings"]),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListLinuxSubscriptionInstances",
        "Instances",
        Id::Key(&["AccountID", "Region", "InstanceID"]),
        Some(("NextToken", "NextToken")),
        &[
            "AccountID",
            "Region",
            "InstanceID",
            "AmiId",
            "InstanceType",
            "Status",
            "SubscriptionName",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListLinuxSubscriptions",
        "Subscriptions",
        Id::Key(&["Name", "Type"]),
        Some(("NextToken", "NextToken")),
        &["Name", "Type"],
        None,
    ),
    Resource::regional_inventory(
        "ListRegisteredSubscriptionProviders",
        "RegisteredSubscriptionProviders",
        Id::Arn("SubscriptionProviderArn"),
        Some(("NextToken", "NextToken")),
        &[
            "SubscriptionProviderArn",
            "SecretArn",
            "SubscriptionProviderStatus",
        ],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("license-manager-linux-subscriptions", GROUPS, RESOURCES)
}
