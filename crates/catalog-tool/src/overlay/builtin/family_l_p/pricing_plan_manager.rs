use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::context(ops![ApprovePaidSubscription], "arn, ifMatch"),
    Group::deny(
        ops![
            AssociateResourcesToSubscription,
            CancelSubscription,
            CancelSubscriptionChange,
            CreateSubscription,
            DisassociateResourcesFromSubscription,
            UpdateSubscription
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetSubscription], "arn"),
];

const RESOURCES: &[Resource] = &[Resource::account_inventory(
    "ListSubscriptions",
    "subscriptionSummaries",
    Id::Arn("arn"),
    Some(("nextToken", "nextToken")),
    &["arn", "status"],
    None,
)];

define_overlay!("pricing-plan-manager", GROUPS, RESOURCES);
