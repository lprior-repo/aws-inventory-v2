use super::support::{
    arn, arn_paged, bound, describe, key_paged, queried, reviewed_with_model_deferrals, scoped,
};
use crate::overlay::{NameError, Scope, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "eventbridge",
        vec![
            queried(
                arn_paged(
                    "ListApiDestinations",
                    "ApiDestinations",
                    "ApiDestinationArn",
                    "NextToken",
                )?,
                &[
                    "ApiDestinationArn",
                    "ConnectionArn",
                    "Name",
                    "ApiDestinationState",
                ],
            )?,
            queried(
                key_paged("ListArchives", "Archives", &["ArchiveName"], "NextToken")?,
                &["ArchiveName", "EventSourceArn", "State", "StateReason"],
            )?,
            queried(
                arn_paged(
                    "ListConnections",
                    "Connections",
                    "ConnectionArn",
                    "NextToken",
                )?,
                &[
                    "ConnectionArn",
                    "Name",
                    "ConnectionState",
                    "StateReason",
                    "AuthorizationType",
                ],
            )?,
            queried(
                scoped(
                    arn_paged("ListEndpoints", "Endpoints", "Arn", "NextToken")?,
                    Scope::Account,
                ),
                &["Arn", "Name", "EndpointId", "State", "StateReason"],
            )?,
            queried(
                bound(
                    describe("DescribeEventBus", "$", arn("Arn")?)?,
                    &[("Name", "ListEventBuses", "Name")],
                )?,
                &["Arn", "Name", "Policy", "Description"],
            )?,
            queried(
                bound(
                    describe("DescribeEventSource", "$", arn("Arn")?)?,
                    &[("Name", "ListEventSources", "Name")],
                )?,
                &["Arn", "Name", "State"],
            )?,
            queried(
                bound(
                    describe("DescribeEndpoint", "$", arn("Arn")?)?,
                    &[("Name", "ListEndpoints", "Name")],
                )?,
                &["Arn", "Name", "EndpointId", "State"],
            )?,
            queried(
                arn_paged("ListEventBuses", "EventBuses", "Arn", "NextToken")?,
                &["Arn", "Name"],
            )?,
            queried(
                arn_paged("ListEventSources", "EventSources", "Arn", "NextToken")?,
                &["Arn", "Name", "State"],
            )?,
            queried(
                key_paged("ListReplays", "Replays", &["ReplayName"], "NextToken")?,
                &["ReplayName", "EventSourceArn", "State", "StateReason"],
            )?,
            queried(
                bound(
                    arn_paged("ListRules", "Rules", "Arn", "NextToken")?,
                    &[("EventBusName", "ListEventBuses", "Name")],
                )?,
                &["Arn", "RoleArn", "Name", "State", "EventBusName"],
            )?,
            queried(
                bound(
                    describe("DescribeRule", "$", arn("Arn")?)?,
                    &[
                        ("Name", "ListRules", "Name"),
                        ("EventBusName", "ListRules", "EventBusName"),
                    ],
                )?,
                &["Arn", "Name", "State", "EventPattern", "Description"],
            )?,
        ],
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
