use super::support::*;

plans! { part_0 {
    ("GetConnection", project!(
            super::regional_arn("Connection", "ConnectionArn", None)?, ["ConnectionArn"],
            expand: from_binding("ConnectionArn", "ListConnections", "ConnectionArn")?)),
    ("GetHost", deferred("Host metadata response does not repeat HostArn. Current selected-record identities cannot use the bound HostArn; ListHosts already supplies stable ARN summaries.")),
    ("GetRepositoryLink", project!(
            super::regional_arn("RepositoryLinkInfo", "RepositoryLinkArn", None)?, ["RepositoryLinkArn"],
            expand: from_binding( "RepositoryLinkId", "ListRepositoryLinks", "RepositoryLinkId", )?)),
    arn_listing("ListConnections", "Connections", "ConnectionArn", "NextToken")?,
    arn_listing("ListHosts", "Hosts", "HostArn", "NextToken")?,
    arn_listing("ListRepositoryLinks", "RepositoryLinks", "RepositoryLinkArn", "NextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CreateConnection, CreateHost, CreateRepositoryLink, CreateSyncConfiguration, DeleteConnection,
    DeleteHost, DeleteRepositoryLink, DeleteSyncConfiguration, GetRepositorySyncStatus,
    GetResourceSyncStatus, GetSyncBlockerSummary, GetSyncConfiguration,
    ListRepositorySyncDefinitions, ListSyncConfigurations, ListTagsForResource, TagResource,
    UntagResource, UpdateHost, UpdateRepositoryLink, UpdateSyncBlocker, UpdateSyncConfiguration,
}
