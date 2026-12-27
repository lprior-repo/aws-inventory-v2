reviewed_service! {
    "grafana", vec![];
    defer "ListPermissions and ListWorkspaceServiceAccounts require WorkspaceId, but ListWorkspaces is denied because workspace responses may contain grafanaToken. ListWorkspaceServiceAccountTokens requires both WorkspaceId and ServiceAccountId, has no callable parent chain, and exposes token metadata. ListVersions is an AWS-managed Grafana software-version catalog, not account-owned inventory." => [
        DescribeWorkspaceAuthentication DescribeWorkspaceConfiguration ListPermissions
        ListTagsForResource ListVersions ListWorkspaceServiceAccountTokens ListWorkspaceServiceAccounts
    ];
    Mutating => [
        AssociateLicense CreateWorkspace CreateWorkspaceApiKey CreateWorkspaceServiceAccount
        CreateWorkspaceServiceAccountToken DeleteWorkspace DeleteWorkspaceApiKey
        DeleteWorkspaceServiceAccount DeleteWorkspaceServiceAccountToken DisassociateLicense TagResource
        UntagResource UpdatePermissions UpdateWorkspace UpdateWorkspaceAuthentication
        UpdateWorkspaceConfiguration
    ];
    Secret => [DescribeWorkspace ListWorkspaces];
}
