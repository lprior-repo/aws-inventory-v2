use super::support::{inventory_rows, karn, kkey, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridge",
        inventory_rows! {
            "ListApiDestinations" => listed("ApiDestinations", karn("ApiDestinationArn"),
                tok2("NextToken", "NextToken"),
                &["ApiDestinationArn", "ConnectionArn", "Name", "ApiDestinationState"]),
            "ListArchives" => listed("Archives", kkey(&["ArchiveName"]), tok2("NextToken", "NextToken"),
                &["ArchiveName", "EventSourceArn", "State", "StateReason"]),
            "ListConnections" => listed("Connections", karn("ConnectionArn"), tok2("NextToken", "NextToken"),
                &["ConnectionArn", "Name", "ConnectionState", "StateReason", "AuthorizationType"]),
            "ListEndpoints" => listed("Endpoints", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Name", "EndpointId", "State", "StateReason"]).account(),
            "DescribeEventBus" => bound("$", karn("Arn"), page(), &[("Name", "ListEventBuses", "Name")],
                &["Arn", "Name", "Policy", "Description"]),
            "DescribeEventSource" => bound("$", karn("Arn"), page(), &[("Name", "ListEventSources", "Name")],
                &["Arn", "Name", "State"]),
            "DescribeEndpoint" => bound("$", karn("Arn"), page(), &[("Name", "ListEndpoints", "Name")],
                &["Arn", "Name", "EndpointId", "State"]),
            "ListEventBuses" => listed("EventBuses", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Name"]),
            "ListEventSources" => listed("EventSources", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Name", "State"]),
            "ListReplays" => listed("Replays", kkey(&["ReplayName"]), tok2("NextToken", "NextToken"),
                &["ReplayName", "EventSourceArn", "State", "StateReason"]),
            "ListRules" => bound("Rules", karn("Arn"), tok2("NextToken", "NextToken"),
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

// Explicit deferrals; use the pinned model only to render their diagnostics.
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
