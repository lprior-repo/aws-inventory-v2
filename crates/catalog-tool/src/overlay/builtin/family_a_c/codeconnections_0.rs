use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetConnection",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ConnectionArn")?,
                    Binding::From {
                        operation: name("ListConnections")?,
                        path: path("ConnectionArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ConnectionArn")?],
                ..super::regional_arn("Connection", "ConnectionArn", None)?
            },
        ),
        (
            "GetHost",
            deferred(
                "Host metadata response does not repeat HostArn. Current selected-record identities cannot use the bound HostArn; ListHosts already supplies stable ARN summaries.",
            ),
        ),
        (
            "GetRepositoryLink",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("RepositoryLinkId")?,
                    Binding::From {
                        operation: name("ListRepositoryLinks")?,
                        path: path("RepositoryLinkId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("RepositoryLinkArn")?],
                ..super::regional_arn("RepositoryLinkInfo", "RepositoryLinkArn", None)?
            },
        ),
        (
            "ListConnections",
            OperationOverlay {
                queryable: vec![path("ConnectionArn")?],
                ..super::regional_arn(
                    "Connections",
                    "ConnectionArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListHosts",
            OperationOverlay {
                queryable: vec![path("HostArn")?],
                ..super::regional_arn("Hosts", "HostArn", Some(("NextToken", "NextToken")))?
            },
        ),
        (
            "ListRepositoryLinks",
            OperationOverlay {
                queryable: vec![path("RepositoryLinkArn")?],
                ..super::regional_arn(
                    "RepositoryLinks",
                    "RepositoryLinkArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateConnection",
    "CreateHost",
    "CreateRepositoryLink",
    "CreateSyncConfiguration",
    "DeleteConnection",
    "DeleteHost",
    "DeleteRepositoryLink",
    "DeleteSyncConfiguration",
    "GetRepositorySyncStatus",
    "GetResourceSyncStatus",
    "GetSyncBlockerSummary",
    "GetSyncConfiguration",
    "ListRepositorySyncDefinitions",
    "ListSyncConfigurations",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateHost",
    "UpdateRepositoryLink",
    "UpdateSyncBlocker",
    "UpdateSyncConfiguration",
];
