use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{RequestRouting, Scope};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AssociateChannel, AssociateManagedNotificationAccountContact,
        AssociateManagedNotificationAdditionalChannel, AssociateOrganizationalUnit, CreateEventRule,
        CreateNotificationConfiguration, DeleteEventRule, DeleteNotificationConfiguration,
        DeregisterNotificationHub, DisableNotificationsAccessForOrganization, DisassociateChannel,
        DisassociateManagedNotificationAccountContact,
        DisassociateManagedNotificationAdditionalChannel, DisassociateOrganizationalUnit,
        EnableNotificationsAccessForOrganization, RegisterNotificationHub, TagResource,
        UntagResource, UpdateEventRule, UpdateManagedNotificationChannelAssociation,
        UpdateNotificationConfiguration,
    ],
    context("arn") => [
        GetEventRule, GetManagedNotificationChildEvent, GetManagedNotificationConfiguration,
        GetManagedNotificationEvent, GetNotificationConfiguration, GetNotificationEvent,
        ListTagsForResource,
    ],
    summary => [GetNotificationsAccessForOrganization],
    context("notificationConfigurationArn") => [
        ListChannels, ListMemberAccounts, ListOrganizationalUnits,
    ],
    context("aggregateManagedNotificationEventArn") => [ListManagedNotificationChildEvents],
    defer("Managed notification events are event history, not durable notification configuration.") => [
        ListManagedNotificationEvents,
    ],
    defer("Notification events are event history, not durable notification configuration.") => [
        ListNotificationEvents,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListNotificationConfigurations", "notificationConfigurations", Id::Arn("arn"), LowerNext,
        &["arn", "name", "status", "subtype"]),
    inventory!(Region "ListManagedNotificationConfigurations", "managedNotificationConfigurations", Id::Arn("arn"), LowerNext,
        &["arn", "name"]),
    inventory!(Account "ListNotificationHubs", "notificationHubs", Id::Key(&["notificationHubRegion"]), LowerNext,
        &["notificationHubRegion"]),
    Resource {
        bindings: &[(
            "notificationConfigurationArn",
            "ListNotificationConfigurations",
            "arn",
        )],
        ..inventory!(Region "ListEventRules", "eventRules", Id::Arn("arn"), LowerNext,
            &["arn", "notificationConfigurationArn", "source", "eventType"])
    },
    Resource {
        bindings: &[(
            "managedNotificationConfigurationArn",
            "ListManagedNotificationConfigurations",
            "arn",
        )],
        ..inventory!(Region "ListManagedNotificationChannelAssociations", "channelAssociations", Id::Correlated(
                &["managedNotificationConfigurationArn"],
                &["channelIdentifier"],
            ), LowerNext,
            &["channelIdentifier", "channelType"])
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("notifications", GROUPS, RESOURCES)?;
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
