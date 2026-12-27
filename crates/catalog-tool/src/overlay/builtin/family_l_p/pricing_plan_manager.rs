use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pricing-plan-manager", &[
    inventory!(Account "ListSubscriptions", "subscriptionSummaries", Id::Arn("arn"), LowerNext,
    &["arn", "status"]),
];
    context("arn, ifMatch") => [ApprovePaidSubscription],
    deny(DenyReason::Mutating) => [
        AssociateResourcesToSubscription, CancelSubscription, CancelSubscriptionChange,
        CreateSubscription, DisassociateResourcesFromSubscription, UpdateSubscription,
    ],
    context("arn") => [GetSubscription],
}
