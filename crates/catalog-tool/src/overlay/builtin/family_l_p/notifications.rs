use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "AssociateChannel",
            "AssociateManagedNotificationAccountContact",
            "AssociateManagedNotificationAdditionalChannel",
            "AssociateOrganizationalUnit",
            "CreateEventRule",
            "CreateNotificationConfiguration",
            "DeleteEventRule",
            "DeleteNotificationConfiguration",
            "DeregisterNotificationHub",
            "DisableNotificationsAccessForOrganization",
            "DisassociateChannel",
            "DisassociateManagedNotificationAccountContact",
            "DisassociateManagedNotificationAdditionalChannel",
            "DisassociateOrganizationalUnit",
            "EnableNotificationsAccessForOrganization",
            "RegisterNotificationHub",
            "TagResource",
            "UntagResource",
            "UpdateEventRule",
            "UpdateManagedNotificationChannelAssociation",
            "UpdateNotificationConfiguration",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "GetEventRule",
            "GetManagedNotificationChildEvent",
            "GetManagedNotificationConfiguration",
            "GetManagedNotificationEvent",
            "GetNotificationConfiguration",
            "GetNotificationEvent",
            "ListTagsForResource",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (arn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetNotificationsAccessForOrganization"],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &[
            "ListChannels",
            "ListMemberAccounts",
            "ListOrganizationalUnits",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (notificationConfigurationArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListManagedNotificationChildEvents"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (aggregateManagedNotificationEventArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListNotificationConfigurations",
        items: "notificationConfigurations",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "name", "status", "subtype"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListManagedNotificationConfigurations",
        items: "managedNotificationConfigurations",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListNotificationHubs",
        items: "notificationHubs",
        id: Id::Key(&["notificationHubRegion"]),
        scope: Scope::Account,
        tokens: Some(("nextToken", "nextToken")),
        query: &["notificationHubRegion"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListEventRules",
        items: "eventRules",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "notificationConfigurationArn", "source", "eventType"],
        tags: None,
        bindings: &[(
            "notificationConfigurationArn",
            "ListNotificationConfigurations",
            "arn",
        )],
        fixed: &[],
    },
    Resource {
        operation: "ListManagedNotificationEvents",
        items: "managedNotificationEvents",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListNotificationEvents",
        items: "notificationEvents",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListManagedNotificationChannelAssociations",
        items: "channelAssociations",
        id: Id::Key(&["channelIdentifier"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["channelIdentifier", "channelType"],
        tags: None,
        bindings: &[(
            "managedNotificationConfigurationArn",
            "ListManagedNotificationConfigurations",
            "arn",
        )],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("notifications", GROUPS, RESOURCES)
}
