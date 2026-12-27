use super::support::{corr, inventory_rows, karn, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridgev2",
        inventory_rows! {
            "ListEventBuses" => listed("EventBuses", karn("EventBusArn"), tok2("NextToken", "NextToken"),
                &["EventBusArn", "Name", "State", "StateReason", "EventBusAccountId"]),
            "ListEventSources" => listed("EventSources", karn("EventSourceArn"), tok2("NextToken", "NextToken"),
                &["EventSourceArn", "EventBusArn", "Name", "Type", "State", "EventSourceAccountId"]),
            "ListSubscribers" => listed("Subscribers", karn("SubscriberArn"), tok2("NextToken", "NextToken"),
                &["SubscriberArn", "EventBusArn", "Name", "Type", "State", "SubscriberAccountId"]),
            "ListResourcePolicies" => bound("PolicySummaries", corr(&["ResourceArn"], &["PolicyName"]),
                tok2("NextToken", "NextToken"), &[("ResourceArn", "ListEventBuses", "EventBusArn")],
                &["PolicyName", "RevisionId"]),
            "DescribeEventBus" => bound("$", karn("EventBusArn"), page(),
                &[("EventBusArn", "ListEventBuses", "EventBusArn")],
                &["EventBusArn", "Name", "Description", "State", "CreationTime", "LastModifiedTime"]),
            "DescribeEventSource" => bound("$", karn("EventSourceArn"), page(),
                &[("EventSourceArn", "ListEventSources", "EventSourceArn")],
                &["EventSourceArn", "EventBusArn", "Name", "Description", "State", "CreationTime", "LastModifiedTime"]),
        }?,
        &[],
        &[("DescribeSubscriber", crate::classes::DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    CreateEventBus, CreateEventSource, CreateSubscriber, DeleteEventBus, DeleteEventSource,
    DeleteResourcePolicy, DeleteSubscriber, GetResourcePolicy, ListTagsForResource, PutEvents,
    PutRawEvents, PutResourcePolicy, RevokeResource, TagResource, UntagResource, UpdateEventBus,
    UpdateEventSource, UpdateSubscriber,
}
