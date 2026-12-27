use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeApiDestination",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Name", "ListApiDestinations", "Name")?,
                queryable: vec![path("ApiDestinationArn")?],
                ..super::regional_arn("$", "ApiDestinationArn", None)?
            },
        ),
        (
            "DescribeArchive",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ArchiveName", "ListArchives", "ArchiveName")?,
                queryable: vec![path("ArchiveName")?, path("ArchiveArn")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("ArchiveName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeConnection",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Name", "ListConnections", "Name")?,
                queryable: vec![path("Name")?],
                exclude_response_members: vec![
                    path("AuthParameters.InvocationHttpParameters.BodyParameters.Value")?,
                    path("AuthParameters.InvocationHttpParameters.HeaderParameters.Value")?,
                    path("AuthParameters.InvocationHttpParameters.QueryStringParameters.Value")?,
                    path(
                        "AuthParameters.OAuthParameters.OAuthHttpParameters.BodyParameters.Value",
                    )?,
                    path(
                        "AuthParameters.OAuthParameters.OAuthHttpParameters.HeaderParameters.Value",
                    )?,
                    path(
                        "AuthParameters.OAuthParameters.OAuthHttpParameters.QueryStringParameters.Value",
                    )?,
                ],
                ..super::regional_arn("$", "ConnectionArn", None)?
            },
        ),
        (
            "DescribeEventBus",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Name", "ListEventBuses", "Name")?,
                queryable: vec![path("Arn")?],
                ..super::regional_arn("$", "Arn", None)?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListApiDestinations",
            "ApiDestinations",
            "ApiDestinationArn",
            "NextToken",
        )?,
        (
            "ListArchives",
            OperationOverlay {
                queryable: vec![path("ArchiveName")?, path("EventSourceArn")?],
                ..read(
                    "Archives",
                    Identity::Key(vec![path("ArchiveName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        arn_listing(
            "ListConnections",
            "Connections",
            "ConnectionArn",
            "NextToken",
        )?,
        arn_listing("ListEventBuses", "EventBuses", "Arn", "NextToken")?,
        arn_listing("ListEventSources", "EventSources", "Arn", "NextToken")?,
        key_listing("ListReplays", "Replays", "ReplayName", "NextToken")?,
        (
            "ListRules",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("EventBusName", "ListEventBuses", "Name")?,
                queryable: vec![path("Arn")?],
                ..super::regional_arn("Rules", "Arn", Some(("NextToken", "NextToken")))?
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ActivateEventSource",
    "CancelReplay",
    "CreateApiDestination",
    "CreateArchive",
    "CreateConnection",
    "CreateEventBus",
    "CreatePartnerEventSource",
    "DeactivateEventSource",
    "DeauthorizeConnection",
    "DeleteApiDestination",
    "DeleteArchive",
    "DeleteConnection",
    "DeleteEventBus",
    "DeletePartnerEventSource",
    "DescribeEventSource",
    "DescribePartnerEventSource",
    "DescribeReplay",
    "DisableRule",
    "EnableRule",
    "ListPartnerEventSourceAccounts",
    "ListPartnerEventSources",
    "ListRuleNamesByTarget",
    "ListTagsForResource",
    "ListTargetsByRule",
    "PutEvents",
    "PutPartnerEvents",
    "PutTargets",
    "RemoveTargets",
    "StartReplay",
    "TagResource",
    "TestEventPattern",
    "UntagResource",
    "UpdateApiDestination",
    "UpdateArchive",
    "UpdateConnection",
];

reviewed_deferrals! {
    "DeleteRule" => Requires(&["Name"], "Deletes the specified rule. Before you can delete the rule, you must remove all targets, using RemoveTargets . When you delete a rule, incoming events might continue to match to the deleted rule. Allow a short period of time for…"),
    "DescribeRule" => Requires(&["Name"], "Describes the specified rule. DescribeRule does not list the targets of a rule. To see the targets associated with a rule, use ListTargetsByRule ."),
    "PutPermission" => Output("not an inventory record", "Running PutPermission permits the specified Amazon Web Services account or Amazon Web Services organization to put events to the specified event bus . Amazon EventBridge (CloudWatch Events) rules in your account are triggered by…"),
    "PutRule" => Requires(&["Name"], "Creates or updates the specified rule. Rules are enabled by default, or based on value of the state. You can disable a rule using DisableRule . A single rule watches for events from a single event bus. Events generated by Amazon…"),
    "RemovePermission" => Output("not an inventory record", "Revokes the permission of another Amazon Web Services account to be able to put events to the specified event bus. Specify the account to revoke by the StatementId value that you associated with the account when you granted it…"),
}
