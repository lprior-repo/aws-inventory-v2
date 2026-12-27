use super::support::{inventory_rows, karn, kkey, next_token, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridge",
        inventory_rows! {
            "ListApiDestinations" => listed("ApiDestinations", karn("ApiDestinationArn"),
                next_token(),
                &["ApiDestinationArn", "ConnectionArn", "Name", "ApiDestinationState"]),
            "ListArchives" => listed("Archives", kkey(&["ArchiveName"]), next_token(),
                &["ArchiveName", "EventSourceArn", "State", "StateReason"]),
            "ListConnections" => listed("Connections", karn("ConnectionArn"), next_token(),
                &["ConnectionArn", "Name", "ConnectionState", "StateReason", "AuthorizationType"]),
            "ListEndpoints" => listed("Endpoints", karn("Arn"), next_token(),
                &["Arn", "Name", "EndpointId", "State", "StateReason"]).account(),
            "DescribeEventBus" => bound("$", karn("Arn"), page(), &[("Name", "ListEventBuses", "Name")],
                &["Arn", "Name", "Policy", "Description"]),
            "DescribeEventSource" => bound("$", karn("Arn"), page(), &[("Name", "ListEventSources", "Name")],
                &["Arn", "Name", "State"]),
            "DescribeEndpoint" => bound("$", karn("Arn"), page(), &[("Name", "ListEndpoints", "Name")],
                &["Arn", "Name", "EndpointId", "State"]),
            "ListEventBuses" => listed("EventBuses", karn("Arn"), next_token(),
                &["Arn", "Name"]),
            "ListEventSources" => listed("EventSources", karn("Arn"), next_token(),
                &["Arn", "Name", "State"]),
            "ListReplays" => listed("Replays", kkey(&["ReplayName"]), next_token(),
                &["ReplayName", "EventSourceArn", "State", "StateReason"]),
            "ListRules" => bound("Rules", karn("Arn"), next_token(),
                &[("EventBusName", "ListEventBuses", "Name")],
                &["Arn", "RoleArn", "Name", "State", "EventBusName"]),
            "DescribeRule" => bound("$", karn("Arn"), page(),
                &[("Name", "ListRules", "Name"), ("EventBusName", "ListRules", "EventBusName")],
                &["Arn", "Name", "State", "EventPattern", "Description"]),
        }?,
        &[
            super::s_eventbridge_decisions_0::ENTRIES,
            super::s_eventbridge_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    ActivateEventSource, CancelReplay, CreateApiDestination, CreateArchive, CreateConnection,
    CreateEndpoint, CreateEventBus, CreatePartnerEventSource, DeactivateEventSource,
    DeauthorizeConnection, DeleteApiDestination, DeleteArchive, DeleteConnection, DeleteEndpoint,
    DeleteEventBus, DeletePartnerEventSource, DeleteRule, DescribeApiDestination, DescribeArchive,
    DescribeConnection, DescribePartnerEventSource, DescribeReplay, DisableRule, EnableRule,
    ListPartnerEventSourceAccounts, ListPartnerEventSources, ListRuleNamesByTarget,
    ListTagsForResource, PutEvents, PutPartnerEvents, PutRule, PutTargets, RemoveTargets,
    StartReplay, TagResource, TestEventPattern, UntagResource, UpdateApiDestination, UpdateArchive,
    UpdateConnection, UpdateEndpoint,
}
