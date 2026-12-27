use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            DeregisterSubscriptionProvider,
            RegisterSubscriptionProvider,
            TagResource,
            UntagResource,
            UpdateServiceSettings
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetRegisteredSubscriptionProvider],
        "SubscriptionProviderArn",
    ),
    Group::summary(ops![GetServiceSettings]),
    Group::context(ops![ListTagsForResource], "resourceArn"),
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

define_overlay!("license-manager-linux-subscriptions", GROUPS, RESOURCES);
