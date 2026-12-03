use super::support::{
    arn, arn_paged, bound, correlated, describe, inventory, queried, reviewed_with_model_deferrals,
    token,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridgev2",
        vec![
            queried(
                arn_paged("ListEventBuses", "EventBuses", "EventBusArn", "NextToken")?,
                &[
                    "EventBusArn",
                    "Name",
                    "State",
                    "StateReason",
                    "EventBusAccountId",
                ],
            )?,
            queried(
                arn_paged(
                    "ListEventSources",
                    "EventSources",
                    "EventSourceArn",
                    "NextToken",
                )?,
                &[
                    "EventSourceArn",
                    "EventBusArn",
                    "Name",
                    "Type",
                    "State",
                    "EventSourceAccountId",
                ],
            )?,
            queried(
                arn_paged(
                    "ListSubscribers",
                    "Subscribers",
                    "SubscriberArn",
                    "NextToken",
                )?,
                &[
                    "SubscriberArn",
                    "EventBusArn",
                    "Name",
                    "Type",
                    "State",
                    "SubscriberAccountId",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListResourcePolicies",
                        "PolicySummaries",
                        correlated(&["ResourceArn"], &["PolicyName"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &[("ResourceArn", "ListEventBuses", "EventBusArn")],
                )?,
                &["PolicyName", "RevisionId"],
            )?,
            queried(
                bound(
                    describe("DescribeEventBus", "$", arn("EventBusArn")?)?,
                    &[("EventBusArn", "ListEventBuses", "EventBusArn")],
                )?,
                &[
                    "EventBusArn",
                    "Name",
                    "Description",
                    "State",
                    "CreationTime",
                    "LastModifiedTime",
                ],
            )?,
            queried(
                bound(
                    describe("DescribeEventSource", "$", arn("EventSourceArn")?)?,
                    &[("EventSourceArn", "ListEventSources", "EventSourceArn")],
                )?,
                &[
                    "EventSourceArn",
                    "EventBusArn",
                    "Name",
                    "Description",
                    "State",
                    "CreationTime",
                    "LastModifiedTime",
                ],
            )?,
        ],
        &[],
        &[("DescribeSubscriber", crate::classes::DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateEventBus",
    "CreateEventSource",
    "CreateSubscriber",
    "DeleteEventBus",
    "DeleteEventSource",
    "DeleteResourcePolicy",
    "DeleteSubscriber",
    "GetResourcePolicy",
    "ListTagsForResource",
    "PutEvents",
    "PutRawEvents",
    "PutResourcePolicy",
    "RevokeResource",
    "TagResource",
    "UntagResource",
    "UpdateEventBus",
    "UpdateEventSource",
    "UpdateSubscriber",
];
