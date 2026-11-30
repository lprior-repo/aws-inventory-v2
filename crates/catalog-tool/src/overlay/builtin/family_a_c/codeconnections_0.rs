use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateConnection",
            deferred_missing_binding(
                &["ConnectionName"],
                "Creates a connection that can then be given to other Amazon Web Services services like CodePipeline so that it can access third-party code repositories. The connection is in pending status until the third-party connection…",
            ),
        ),
        (
            "CreateHost",
            deferred_missing_binding(
                &["Name", "ProviderType", "ProviderEndpoint"],
                "Creates a resource that represents the infrastructure where a third-party provider is installed. The host is used when you create connections to an installed third-party provider type, such as GitHub Enterprise Server. You create…",
            ),
        ),
        (
            "CreateRepositoryLink",
            deferred_missing_binding(
                &["ConnectionArn", "OwnerId", "RepositoryName"],
                "Creates a link to a specified external Git repository. A repository link allows Git sync to monitor and sync changes to files in a specified Git repository.",
            ),
        ),
        (
            "CreateSyncConfiguration",
            deferred_missing_binding(
                &[
                    "Branch",
                    "ConfigFile",
                    "RepositoryLinkId",
                    "ResourceName",
                    "RoleArn",
                    "SyncType",
                ],
                "Creates a sync configuration which allows Amazon Web Services to sync content from a Git repository to update a specified Amazon Web Services resource. Parameters for the sync configuration are determined by the sync type.",
            ),
        ),
        (
            "DeleteConnection",
            deferred_missing_binding(&["ConnectionArn"], "The connection to be deleted."),
        ),
        (
            "DeleteHost",
            deferred_missing_binding(
                &["HostArn"],
                "The host to be deleted. Before you delete a host, all connections associated to the host must be deleted. A host cannot be deleted if it is in the VPC_CONFIG_INITIALIZING or VPC_CONFIG_DELETING state.",
            ),
        ),
        (
            "DeleteRepositoryLink",
            deferred_missing_binding(
                &["RepositoryLinkId"],
                "Deletes the association between your connection and a specified external Git repository.",
            ),
        ),
        (
            "DeleteSyncConfiguration",
            deferred_missing_binding(
                &["SyncType", "ResourceName"],
                "Deletes the sync configuration for a specified repository and connection.",
            ),
        ),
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
            "GetRepositorySyncStatus",
            deferred_missing_binding(
                &["Branch", "RepositoryLinkId", "SyncType"],
                "Returns details about the sync status for a repository. A repository sync uses Git sync to push and pull changes from your remote repository.",
            ),
        ),
        (
            "GetResourceSyncStatus",
            deferred_missing_binding(
                &["ResourceName", "SyncType"],
                "Returns the status of the sync with the Git repository for a specific Amazon Web Services resource.",
            ),
        ),
        (
            "GetSyncBlockerSummary",
            deferred_missing_binding(
                &["SyncType", "ResourceName"],
                "Returns a list of the most recent sync blockers.",
            ),
        ),
        (
            "GetSyncConfiguration",
            deferred_missing_binding(
                &["SyncType", "ResourceName"],
                "Returns details about a sync configuration, including the sync type and resource name. A sync configuration allows the configuration to sync (push and pull) changes from the remote repository for a specified branch in a Git…",
            ),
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
    Ok(vec![
        (
            "ListRepositorySyncDefinitions",
            deferred_missing_binding(
                &["RepositoryLinkId", "SyncType"],
                "Lists the repository sync definitions for repository links in your account.",
            ),
        ),
        (
            "ListSyncConfigurations",
            deferred_missing_binding(
                &["RepositoryLinkId", "SyncType"],
                "Returns a list of sync configurations for a specified repository.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Gets the set of key-value pairs (metadata) that are used to manage the resource.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Adds to or modifies the tags of the given resource. Tags are metadata that can be used to manage a resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Removes tags from an Amazon Web Services resource.",
            ),
        ),
        (
            "UpdateHost",
            deferred_missing_binding(
                &["HostArn"],
                "Updates a specified host with the provided configurations.",
            ),
        ),
        (
            "UpdateRepositoryLink",
            deferred_missing_binding(
                &["RepositoryLinkId"],
                "Updates the association between your connection and a specified external Git repository. A repository link allows Git sync to monitor and sync changes to files in a specified Git repository.",
            ),
        ),
        (
            "UpdateSyncBlocker",
            deferred_missing_binding(
                &["Id", "SyncType", "ResourceName", "ResolvedReason"],
                "Allows you to update the status of a sync blocker, resolving the blocker and allowing syncing to continue.",
            ),
        ),
        (
            "UpdateSyncConfiguration",
            deferred_missing_binding(
                &["ResourceName", "SyncType"],
                "Updates the sync configuration for your connection and a specified external Git repository.",
            ),
        ),
    ])
}
