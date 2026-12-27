use super::support::{corr, inventory_rows, karn, next_token, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridgev2",
        inventory_rows! {
            "ListEventBuses" => listed("EventBuses", karn("EventBusArn"), next_token(),
                &["EventBusArn", "Name", "State", "StateReason", "EventBusAccountId"]),
            "ListEventSources" => listed("EventSources", karn("EventSourceArn"), next_token(),
                &["EventSourceArn", "EventBusArn", "Name", "Type", "State", "EventSourceAccountId"]),
            "ListSubscribers" => listed("Subscribers", karn("SubscriberArn"), next_token(),
                &["SubscriberArn", "EventBusArn", "Name", "Type", "State", "SubscriberAccountId"]),
            "ListResourcePolicies" => bound("PolicySummaries", corr(&["ResourceArn"], &["PolicyName"]),
                next_token(), &[("ResourceArn", "ListEventBuses", "EventBusArn")],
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

super::super::lowering::model_deferrals! { pub(super),
    CreateEventBus, CreateEventSource, CreateSubscriber, DeleteEventBus, DeleteEventSource,
    DeleteResourcePolicy, DeleteSubscriber, GetResourcePolicy, ListTagsForResource, PutEvents,
    PutRawEvents, PutResourcePolicy, RevokeResource, TagResource, UntagResource, UpdateEventBus,
    UpdateEventSource, UpdateSubscriber,
}
