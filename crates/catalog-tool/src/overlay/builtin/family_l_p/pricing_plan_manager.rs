use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    context("arn, ifMatch") => [ApprovePaidSubscription],
    deny(DenyReason::Mutating) => [
        AssociateResourcesToSubscription, CancelSubscription, CancelSubscriptionChange,
        CreateSubscription, DisassociateResourcesFromSubscription, UpdateSubscription,
    ],
    context("arn") => [GetSubscription],
};

const RESOURCES: &[Resource] = &[
    inventory!(Account "ListSubscriptions", "subscriptionSummaries", Id::Arn("arn"), LowerNext,
    &["arn", "status"]),
];

define_overlay!("pricing-plan-manager", GROUPS, RESOURCES);
