use super::support::{corr, entries, karn, op, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridgev2",
        entries(&[
            op(
                "ListEventBuses",
                "EventBuses",
                karn("EventBusArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "EventBusArn",
                "Name",
                "State",
                "StateReason",
                "EventBusAccountId",
            ]),
            op(
                "ListEventSources",
                "EventSources",
                karn("EventSourceArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "EventSourceArn",
                "EventBusArn",
                "Name",
                "Type",
                "State",
                "EventSourceAccountId",
            ]),
            op(
                "ListSubscribers",
                "Subscribers",
                karn("SubscriberArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "SubscriberArn",
                "EventBusArn",
                "Name",
                "Type",
                "State",
                "SubscriberAccountId",
            ]),
            op(
                "ListResourcePolicies",
                "PolicySummaries",
                corr(&["ResourceArn"], &["PolicyName"]),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("ResourceArn", "ListEventBuses", "EventBusArn")])
            .query(&["PolicyName", "RevisionId"]),
            op("DescribeEventBus", "$", karn("EventBusArn"), page())
                .bind(&[("EventBusArn", "ListEventBuses", "EventBusArn")])
                .query(&[
                    "EventBusArn",
                    "Name",
                    "Description",
                    "State",
                    "CreationTime",
                    "LastModifiedTime",
                ]),
            op("DescribeEventSource", "$", karn("EventSourceArn"), page())
                .bind(&[("EventSourceArn", "ListEventSources", "EventSourceArn")])
                .query(&[
                    "EventSourceArn",
                    "EventBusArn",
                    "Name",
                    "Description",
                    "State",
                    "CreationTime",
                    "LastModifiedTime",
                ]),
        ])?,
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
