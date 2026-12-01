use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteRule",
            deferred_missing_binding(
                &["Name"],
                "Deletes the specified rule. Before you can delete the rule, you must remove all targets, using RemoveTargets . When you delete a rule, incoming events might continue to match to the deleted rule. Allow a short period of time for…",
            ),
        ),
        (
            "DescribeApiDestination",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Name")?,
                    Binding::From {
                        operation: name("ListApiDestinations")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ApiDestinationArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("ApiDestinationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeArchive",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ArchiveName")?,
                    Binding::From {
                        operation: name("ListArchives")?,
                        path: path("ArchiveName")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                bind: [(
                    path("Name")?,
                    Binding::From {
                        operation: name("ListConnections")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                ..read(
                    "$",
                    Identity::Arn(path("ConnectionArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeEventBus",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Name")?,
                    Binding::From {
                        operation: name("ListEventBuses")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "$",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeRule",
            deferred_missing_binding(
                &["Name"],
                "Describes the specified rule. DescribeRule does not list the targets of a rule. To see the targets associated with a rule, use ListTargetsByRule .",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListApiDestinations",
            OperationOverlay {
                queryable: vec![path("ApiDestinationArn")?],
                ..read(
                    "ApiDestinations",
                    Identity::Arn(path("ApiDestinationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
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
        (
            "ListConnections",
            OperationOverlay {
                queryable: vec![path("ConnectionArn")?],
                ..read(
                    "Connections",
                    Identity::Arn(path("ConnectionArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventBuses",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "EventBuses",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventSources",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "EventSources",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListReplays",
            OperationOverlay {
                queryable: vec![path("ReplayName")?],
                ..read(
                    "Replays",
                    Identity::Key(vec![path("ReplayName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRules",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("EventBusName")?,
                    Binding::From {
                        operation: name("ListEventBuses")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "Rules",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "PutPermission",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Running PutPermission permits the specified Amazon Web Services account or Amazon Web Services organization to put events to the specified event bus . Amazon EventBridge (CloudWatch Events) rules in your account are triggered by…",
            ),
        ),
        (
            "PutRule",
            deferred_missing_binding(
                &["Name"],
                "Creates or updates the specified rule. Rules are enabled by default, or based on value of the state. You can disable a rule using DisableRule . A single rule watches for events from a single event bus. Events generated by Amazon…",
            ),
        ),
        (
            "RemovePermission",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Revokes the permission of another Amazon Web Services account to be able to put events to the specified event bus. Specify the account to revoke by the StatementId value that you associated with the account when you granted it…",
            ),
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
