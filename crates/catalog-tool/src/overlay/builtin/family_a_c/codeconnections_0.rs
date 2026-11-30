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
                ..read(
                    "Connection",
                    Identity::Arn(path("ConnectionArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                ..read(
                    "RepositoryLinkInfo",
                    Identity::Arn(path("RepositoryLinkArn")?),
                    Scope::Region,
                    Paginator::None,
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
            "ListHosts",
            OperationOverlay {
                queryable: vec![path("HostArn")?],
                ..read(
                    "Hosts",
                    Identity::Arn(path("HostArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRepositoryLinks",
            OperationOverlay {
                queryable: vec![path("RepositoryLinkArn")?],
                ..read(
                    "RepositoryLinks",
                    Identity::Arn(path("RepositoryLinkArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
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
