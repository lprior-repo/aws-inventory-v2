use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{RequestRouting, Scope};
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
    Group {
        operations: &["ListManagedNotificationEvents"],
        class: OverlayClass::Defer,
        reason: Some(
            "Managed notification events are event history, not durable notification configuration.",
        ),
    },
    Group {
        operations: &["ListNotificationEvents"],
        class: OverlayClass::Defer,
        reason: Some(
            "Notification events are event history, not durable notification configuration.",
        ),
    },
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListNotificationConfigurations",
        "notificationConfigurations",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "name", "status", "subtype"],
        None,
    ),
    Resource::regional_inventory(
        "ListManagedNotificationConfigurations",
        "managedNotificationConfigurations",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "name"],
        None,
    ),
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
        operation: "ListManagedNotificationChannelAssociations",
        items: "channelAssociations",
        id: Id::Correlated(
            &["managedNotificationConfigurationArn"],
            &["channelIdentifier"],
        ),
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
    let mut service = compile("notifications", GROUPS, RESOURCES)?;
    // AWS User Notifications configuration and hub APIs are account-wide and
    // their control plane is only available in us-east-1.
    service
        .operations
        .values_mut()
        .filter(|operation| operation.scope.is_some())
        .for_each(|operation| {
            operation.scope = Some(Scope::Account);
            operation.routing = RequestRouting::FixedRegion {
                region: "us-east-1".to_owned(),
            };
        });
    Ok(service)
}
