use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "DeregisterSubscriptionProvider",
            "RegisterSubscriptionProvider",
            "TagResource",
            "UntagResource",
            "UpdateServiceSettings",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["GetRegisteredSubscriptionProvider"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (SubscriptionProviderArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetServiceSettings"],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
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
