use super::support::{entries, karn, kkey, op, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridge",
        entries(&[
            op(
                "ListApiDestinations",
                "ApiDestinations",
                karn("ApiDestinationArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ApiDestinationArn",
                "ConnectionArn",
                "Name",
                "ApiDestinationState",
            ]),
            op(
                "ListArchives",
                "Archives",
                kkey(&["ArchiveName"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ArchiveName", "EventSourceArn", "State", "StateReason"]),
            op(
                "ListConnections",
                "Connections",
                karn("ConnectionArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ConnectionArn",
                "Name",
                "ConnectionState",
                "StateReason",
                "AuthorizationType",
            ]),
            op(
                "ListEndpoints",
                "Endpoints",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .account()
            .query(&["Arn", "Name", "EndpointId", "State", "StateReason"]),
            op("DescribeEventBus", "$", karn("Arn"), page())
                .bind(&[("Name", "ListEventBuses", "Name")])
                .query(&["Arn", "Name", "Policy", "Description"]),
            op("DescribeEventSource", "$", karn("Arn"), page())
                .bind(&[("Name", "ListEventSources", "Name")])
                .query(&["Arn", "Name", "State"]),
            op("DescribeEndpoint", "$", karn("Arn"), page())
                .bind(&[("Name", "ListEndpoints", "Name")])
                .query(&["Arn", "Name", "EndpointId", "State"]),
            op(
                "ListEventBuses",
                "EventBuses",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn", "Name"]),
            op(
                "ListEventSources",
                "EventSources",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn", "Name", "State"]),
            op(
                "ListReplays",
                "Replays",
                kkey(&["ReplayName"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ReplayName", "EventSourceArn", "State", "StateReason"]),
            op(
                "ListRules",
                "Rules",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("EventBusName", "ListEventBuses", "Name")])
            .query(&["Arn", "RoleArn", "Name", "State", "EventBusName"]),
            op("DescribeRule", "$", karn("Arn"), page())
                .bind(&[
                    ("Name", "ListRules", "Name"),
                    ("EventBusName", "ListRules", "EventBusName"),
                ])
                .query(&["Arn", "Name", "State", "EventPattern", "Description"]),
        ])?,
        &[
            super::s_eventbridge_decisions_0::ENTRIES,
            super::s_eventbridge_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ActivateEventSource",
    "CancelReplay",
    "CreateApiDestination",
    "CreateArchive",
    "CreateConnection",
    "CreateEndpoint",
    "CreateEventBus",
    "CreatePartnerEventSource",
    "DeactivateEventSource",
    "DeauthorizeConnection",
    "DeleteApiDestination",
    "DeleteArchive",
    "DeleteConnection",
    "DeleteEndpoint",
    "DeleteEventBus",
    "DeletePartnerEventSource",
    "DeleteRule",
    "DescribeApiDestination",
    "DescribeArchive",
    "DescribeConnection",
    "DescribePartnerEventSource",
    "DescribeReplay",
    "DisableRule",
    "EnableRule",
    "ListPartnerEventSourceAccounts",
    "ListPartnerEventSources",
    "ListRuleNamesByTarget",
    "ListTagsForResource",
    "PutEvents",
    "PutPartnerEvents",
    "PutRule",
    "PutTargets",
    "RemoveTargets",
    "StartReplay",
    "TagResource",
    "TestEventPattern",
    "UntagResource",
    "UpdateApiDestination",
    "UpdateArchive",
    "UpdateConnection",
    "UpdateEndpoint",
];
