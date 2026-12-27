use super::rows::{BindingSpec, FixedSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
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

reviewed_service! {
    "workspaces", ROWS;
    Mutating => "AcceptAccountLinkInvitation AssociateAccountModels AssociateAgentEnforcedPolicy AssociateConnectionAlias AssociateIpGroups AssociateWorkspaceAgenticConnectors AssociateWorkspaceAgenticContexts AssociateWorkspaceApplication AssociateWorkspaceEnforcedPolicy AssociateWorkspaceModels AuthorizeIpRules CreateAccountLinkInvitation CreateAgentEnforcedPolicy CreateAgenticContext CreateAgenticPersonaConfiguration CreateConnectClientAddIn CreateConnectionAlias CreateIpGroup CreateStandbyWorkspaces CreateTags CreateUpdatedWorkspaceImage CreateWorkspaceBundle CreateWorkspaceEnforcedPolicy CreateWorkspaceImage CreateWorkspaces CreateWorkspacesPool DeleteAccountLinkInvitation DeleteAgentEnforcedPolicy DeleteAgenticContext DeleteAgenticPersonaConfiguration DeleteClientBranding DeleteConnectClientAddIn DeleteConnectionAlias DeleteIpGroup DeleteTags DeleteWorkspaceBundle DeleteWorkspaceEnforcedPolicy DeleteWorkspaceImage DeployWorkspaceApplications DeregisterWorkspaceDirectory DisassociateAccountModels DisassociateConnectionAlias DisassociateIpGroups DisassociateWorkspaceAgenticConnectors DisassociateWorkspaceAgenticContexts DisassociateWorkspaceApplication DisassociateWorkspaceModels ImportClientBranding ImportCustomWorkspaceImage ImportWorkspaceImage MigrateWorkspace ModifyAccount ModifyCertificateBasedAuthProperties ModifyClientProperties ModifyEndpointEncryptionMode ModifySamlProperties ModifySelfservicePermissions ModifyStreamingProperties ModifyWorkspaceAccessProperties ModifyWorkspaceCreationProperties ModifyWorkspaceProperties ModifyWorkspaceState RebootWorkspaces RebuildWorkspaces RegisterWorkspaceDirectory RejectAccountLinkInvitation RestoreWorkspace RevokeIpRules StartAgenticAccountSetup StartWorkspaces StartWorkspacesPool StopWorkspaces StopWorkspacesPool TerminateWorkspaces TerminateWorkspacesPool TerminateWorkspacesPoolSession UpdateAgenticConnectorActivationStatus UpdateConnectClientAddIn UpdateConnectionAliasPermission UpdateRulesOfIpGroup UpdateWorkspaceBundle UpdateWorkspaceImagePermission UpdateWorkspacesPool";
    Custom("Requires explicit agent-policy identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetAgentEnforcedPolicy";
    Custom("Requires explicit runtime identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetAgentRuntime";
    Custom("Requires explicit connector identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetAgenticConnector";
    Custom("Requires explicit context identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetAgenticContextMetadata";
    Custom("Requires explicit persona configuration identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetAgenticPersonaConfiguration";
    Custom("Requires explicit model identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetModel";
    Custom("Requires explicit workspace-policy identifiers; no reviewed inventory enumeration supplies the full request binding.") => "BatchGetWorkspaceEnforcedPolicy";
    Missing("Name, SourceImageId, SourceRegion") => "CopyWorkspaceImage";
    Aggregate => "DescribeAccount DescribeAccountModifications DescribeWorkspacesConnectionStatus";
    Missing("ApplicationId, AssociatedResourceTypes") => "DescribeApplicationAssociations";
    Missing("BundleId, AssociatedResourceTypes") => "DescribeBundleAssociations";
    Missing("ResourceId") => "DescribeClientBranding DescribeConnectClientAddIns";
    Missing("ResourceIds") => "DescribeClientProperties";
    Missing("AliasId") => "DescribeConnectionAliasPermissions";
    Missing("ImageId") => "DescribeCustomWorkspaceImageImport DescribeWorkspaceImagePermissions";
    Missing("ImageId, AssociatedResourceTypes") => "DescribeImageAssociations";
    TagOnly => "DescribeTags";
    Missing("WorkspaceId, AssociatedResourceTypes") => "DescribeWorkspaceAssociations";
    Missing("WorkspaceId") => "DescribeWorkspaceSnapshots";
    Missing("PoolId") => "DescribeWorkspacesPoolSessions";
    Custom("Requires account setup state, with no reviewed account-scoped resource identity contract.") => "GetAgenticAccountSetup";
    Custom("Requires a caller-supplied agentic context identifier not produced by a reviewed inventory root.") => "GetAgenticContext";
    Custom("Requires workspace configuration context not emitted by a reviewed complete workspace binding.") => "GetAgenticWorkspaceConfiguration";
    Custom("Requires a reviewed account/workspace parent binding for policy enumeration; none is available.") => "ListAgentEnforcedPolicies";
    Missing("ManagementCidrRangeConstraint") => "ListAvailableManagementCidrRanges";
    Custom("Returns model reference metadata without a workspace resource identity; no inventory policy is approved.") => "ListSupportedModels";
    Custom("Requires a reviewed workspace parent binding for policy enumeration; none is available.") => "ListWorkspaceEnforcedPolicies";
}

const ACCOUNT_LINK_FIELDS: &[&str] = &[
    "AccountLinkId",
    "AccountLinkStatus",
    "SourceAccountId",
    "TargetAccountId",
];
