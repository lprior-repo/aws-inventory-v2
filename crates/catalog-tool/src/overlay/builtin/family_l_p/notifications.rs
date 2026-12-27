use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{RequestRouting, Scope};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::context(
        &[
            "GetEventRule",
            "GetManagedNotificationChildEvent",
            "GetManagedNotificationConfiguration",
            "GetManagedNotificationEvent",
            "GetNotificationConfiguration",
            "GetNotificationEvent",
            "ListTagsForResource",
        ],
        "arn",
    ),
    Group::summary(&["GetNotificationsAccessForOrganization"]),
    Group::context(
        &[
            "ListChannels",
            "ListMemberAccounts",
            "ListOrganizationalUnits",
        ],
        "notificationConfigurationArn",
    ),
    Group::context(
        &["ListManagedNotificationChildEvents"],
        "aggregateManagedNotificationEventArn",
    ),
    Group::defer(
        &["ListManagedNotificationEvents"],
        "Managed notification events are event history, not durable notification configuration.",
    ),
    Group::defer(
        &["ListNotificationEvents"],
        "Notification events are event history, not durable notification configuration.",
    ),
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
    Resource::account_inventory(
        "ListNotificationHubs",
        "notificationHubs",
        Id::Key(&["notificationHubRegion"]),
        Some(("nextToken", "nextToken")),
        &["notificationHubRegion"],
        None,
    ),
    Resource {
        bindings: &[(
            "notificationConfigurationArn",
            "ListNotificationConfigurations",
            "arn",
        )],
        ..Resource::regional_inventory(
            "ListEventRules",
            "eventRules",
            Id::Arn("arn"),
            Some(("nextToken", "nextToken")),
            &["arn", "notificationConfigurationArn", "source", "eventType"],
            None,
        )
    },
    Resource {
        bindings: &[(
            "managedNotificationConfigurationArn",
            "ListManagedNotificationConfigurations",
            "arn",
        )],
        ..Resource::regional_inventory(
            "ListManagedNotificationChannelAssociations",
            "channelAssociations",
            Id::Correlated(
                &["managedNotificationConfigurationArn"],
                &["channelIdentifier"],
            ),
            Some(("nextToken", "nextToken")),
            &["channelIdentifier", "channelType"],
            None,
        )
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
