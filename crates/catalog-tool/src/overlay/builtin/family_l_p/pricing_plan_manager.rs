use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::context(&["ApprovePaidSubscription"], "arn, ifMatch"),
    Group::deny(
        &[
            "AssociateResourcesToSubscription",
            "CancelSubscription",
            "CancelSubscriptionChange",
            "CreateSubscription",
            "DisassociateResourcesFromSubscription",
            "UpdateSubscription",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetSubscription"], "arn"),
];

const RESOURCES: &[Resource] = &[Resource::account_inventory(
    "ListSubscriptions",
    "subscriptionSummaries",
    Id::Arn("arn"),
    Some(("nextToken", "nextToken")),
    &["arn", "status"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pricing-plan-manager", GROUPS, RESOURCES)
}
