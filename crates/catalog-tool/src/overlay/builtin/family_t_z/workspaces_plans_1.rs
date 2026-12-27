use super::rows::{BindingSpec, FixedSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    DescribeApplications => "Applications", Key(&["ApplicationId"]),
        &["ApplicationId", "Description", "LicenseType", "Name", "Owner", "State"], tokens: NEXT,
        page_size: Some(25), bindings: &[BindingSpec::Account("Owner")];
    DescribeConnectionAliases => "ConnectionAliases", Key(&["AliasId"]),
        &["ConnectionString", "AliasId", "State", "OwnerAccountId"], tokens: NEXT;
    DescribeIpGroups => "Result", Key(&["groupId"]), &["groupId", "groupName", "groupDesc"], tokens: NEXT;
    DescribeWorkspaceBundles => "Bundles", Key(&["BundleId"]),
        &["BundleId", "Name", "Owner", "Description", "ImageId", "State", "BundleType"], tokens: NEXT;
    DescribeWorkspaceDirectories => "Directories", Key(&["DirectoryId"]),
        &[
            "DirectoryId", "Alias", "DirectoryName", "RegistrationCode", "CustomerUserName",
            "IamRoleId", "DirectoryType", "WorkspaceSecurityGroupId", "State", "Tenancy",
            "EndpointEncryptionMode", "WorkspaceDirectoryName", "WorkspaceDirectoryDescription",
            "UserIdentityType", "WorkspaceType", "ErrorMessage",
        ], tokens: NEXT;
    DescribeWorkspaceImages => "Images", Key(&["ImageId"]),
        &[
            "ImageId", "Name", "Description", "State", "RequiredTenancy", "ErrorCode", "ErrorMessage",
            "OwnerAccountId",
        ], tokens: NEXT, fixed: Some(FixedSpec::String("ImageType", "OWNED"));
    DescribeWorkspaces => "Workspaces", Key(&["WorkspaceId"]),
        &[
            "WorkspaceId", "DirectoryId", "UserName", "IpAddress", "Ipv6Address", "State", "BundleId",
            "SubnetId", "ErrorMessage", "ErrorCode", "ComputerName", "VolumeEncryptionKey",
            "UserVolumeEncryptionEnabled", "RootVolumeEncryptionEnabled", "WorkspaceName",
        ], tokens: NEXT, page_size: Some(25);
    DescribeWorkspacesPools => "WorkspacesPools", Arn("PoolArn"),
        &["PoolId", "PoolArn", "PoolName", "Description", "State", "BundleId", "DirectoryId", "RunningMode"],
        tokens: NEXT;
    GetAccountLink => "AccountLink", Key(&["AccountLinkId"]), ACCOUNT_LINK_FIELDS,
        bindings: &[BindingSpec::From("LinkId", "ListAccountLinks", "AccountLinkId")];
    ListAccountLinks => "AccountLinks", Key(&["AccountLinkId"]), ACCOUNT_LINK_FIELDS, tokens: NEXT,
        page_size: Some(25);
    ListAccountModels => "Models", Key(&["ModelId"]), &["ModelId", "Name", "Status"], tokens: NEXT;
    ListAgenticConnectors => "AgenticConnectorSummaries", Key(&["Id"]),
        &["Id", "Name", "Description", "ServerType", "AuthType", "ActivationStatus"], tokens: NEXT;
    ListAgenticContexts => "AgenticContextSummaries", Key(&["Id"]),
        &["Id", "Name", "Description", "ContextType"], tokens: NEXT;
    ListAgenticPersonaConfigurations => "AgenticPersonaConfigurationSummaries", Key(&["Id"]),
        &["Id", "Name", "Description"], tokens: NEXT;
};

const ACCOUNT_LINK_FIELDS: &[&str] = &[
    "AccountLinkId",
    "AccountLinkStatus",
    "SourceAccountId",
    "TargetAccountId",
];
