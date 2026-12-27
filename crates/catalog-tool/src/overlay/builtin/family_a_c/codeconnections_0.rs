use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetConnection",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ConnectionArn", "ListConnections", "ConnectionArn")?,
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
                bind: from_binding(
                    "RepositoryLinkId",
                    "ListRepositoryLinks",
                    "RepositoryLinkId",
                )?,
                queryable: vec![path("RepositoryLinkArn")?],
                ..super::regional_arn("RepositoryLinkInfo", "RepositoryLinkArn", None)?
            },
        ),
        arn_listing(
            "ListConnections",
            "Connections",
            "ConnectionArn",
            "NextToken",
        )?,
        arn_listing("ListHosts", "Hosts", "HostArn", "NextToken")?,
        arn_listing(
            "ListRepositoryLinks",
            "RepositoryLinks",
            "RepositoryLinkArn",
            "NextToken",
        )?,
    ])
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
