use super::{Policy, extra_plans, reviewed, workspaces_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces",
        vec![
            (
                "DescribeApplications",
                workspaces_plans_1::describe_applications()?,
            ),
            (
                "DescribeConnectionAliases",
                workspaces_plans_1::describe_connection_aliases()?,
            ),
            (
                "DescribeIpGroups",
                workspaces_plans_1::describe_ip_groups()?,
            ),
            (
                "DescribeWorkspaceBundles",
                workspaces_plans_1::describe_workspace_bundles()?,
            ),
            (
                "DescribeWorkspaceDirectories",
                workspaces_plans_1::describe_workspace_directories()?,
            ),
            (
                "DescribeWorkspaceImages",
                workspaces_plans_1::describe_workspace_images()?,
            ),
            (
                "DescribeWorkspaces",
                workspaces_plans_1::describe_workspaces()?,
            ),
            (
                "DescribeWorkspacesPools",
                workspaces_plans_1::describe_workspaces_pools()?,
            ),
            ("GetAccountLink", extra_plans::get_account_link()?),
            (
                "ListAccountLinks",
                workspaces_plans_1::list_account_links()?,
            ),
            (
                "ListAccountModels",
                workspaces_plans_1::list_account_models()?,
            ),
            (
                "ListAgenticConnectors",
                workspaces_plans_1::list_agentic_connectors()?,
            ),
            (
                "ListAgenticContexts",
                workspaces_plans_1::list_agentic_contexts()?,
            ),
            (
                "ListAgenticPersonaConfigurations",
                workspaces_plans_1::list_agentic_persona_configurations()?,
            ),
        ],
        &[
            (
                "AcceptAccountLinkInvitation AssociateAccountModels AssociateAgentEnforcedPolicy AssociateConnectionAlias AssociateIpGroups AssociateWorkspaceAgenticConnectors AssociateWorkspaceAgenticContexts AssociateWorkspaceApplication AssociateWorkspaceEnforcedPolicy AssociateWorkspaceModels AuthorizeIpRules CreateAccountLinkInvitation CreateAgentEnforcedPolicy CreateAgenticContext CreateAgenticPersonaConfiguration CreateConnectClientAddIn CreateConnectionAlias CreateIpGroup CreateStandbyWorkspaces CreateTags CreateUpdatedWorkspaceImage CreateWorkspaceBundle CreateWorkspaceEnforcedPolicy CreateWorkspaceImage CreateWorkspaces CreateWorkspacesPool DeleteAccountLinkInvitation DeleteAgentEnforcedPolicy DeleteAgenticContext DeleteAgenticPersonaConfiguration DeleteClientBranding DeleteConnectClientAddIn DeleteConnectionAlias DeleteIpGroup DeleteTags DeleteWorkspaceBundle DeleteWorkspaceEnforcedPolicy DeleteWorkspaceImage DeployWorkspaceApplications DeregisterWorkspaceDirectory DisassociateAccountModels DisassociateConnectionAlias DisassociateIpGroups DisassociateWorkspaceAgenticConnectors DisassociateWorkspaceAgenticContexts DisassociateWorkspaceApplication DisassociateWorkspaceModels ImportClientBranding ImportCustomWorkspaceImage ImportWorkspaceImage MigrateWorkspace ModifyAccount ModifyCertificateBasedAuthProperties ModifyClientProperties ModifyEndpointEncryptionMode ModifySamlProperties ModifySelfservicePermissions ModifyStreamingProperties ModifyWorkspaceAccessProperties ModifyWorkspaceCreationProperties ModifyWorkspaceProperties ModifyWorkspaceState RebootWorkspaces RebuildWorkspaces RegisterWorkspaceDirectory RejectAccountLinkInvitation RestoreWorkspace RevokeIpRules StartAgenticAccountSetup StartWorkspaces StartWorkspacesPool StopWorkspaces StopWorkspacesPool TerminateWorkspaces TerminateWorkspacesPool TerminateWorkspacesPoolSession UpdateAgenticConnectorActivationStatus UpdateConnectClientAddIn UpdateConnectionAliasPermission UpdateRulesOfIpGroup UpdateWorkspaceBundle UpdateWorkspaceImagePermission UpdateWorkspacesPool",
                Policy::Mutating,
            ),
            (
                "BatchGetAgentEnforcedPolicy",
                Policy::Custom(
                    "Requires explicit agent-policy identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetAgentRuntime",
                Policy::Custom(
                    "Requires explicit runtime identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetAgenticConnector",
                Policy::Custom(
                    "Requires explicit connector identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetAgenticContextMetadata",
                Policy::Custom(
                    "Requires explicit context identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetAgenticPersonaConfiguration",
                Policy::Custom(
                    "Requires explicit persona configuration identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetModel",
                Policy::Custom(
                    "Requires explicit model identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "BatchGetWorkspaceEnforcedPolicy",
                Policy::Custom(
                    "Requires explicit workspace-policy identifiers; no reviewed inventory enumeration supplies the full request binding.",
                ),
            ),
            (
                "CopyWorkspaceImage",
                Policy::Missing("Name, SourceImageId, SourceRegion"),
            ),
            (
                "DescribeAccount DescribeAccountModifications DescribeWorkspacesConnectionStatus",
                Policy::Aggregate,
            ),
            (
                "DescribeApplicationAssociations",
                Policy::Missing("ApplicationId, AssociatedResourceTypes"),
            ),
            (
                "DescribeBundleAssociations",
                Policy::Missing("BundleId, AssociatedResourceTypes"),
            ),
            (
                "DescribeClientBranding DescribeConnectClientAddIns",
                Policy::Missing("ResourceId"),
            ),
            ("DescribeClientProperties", Policy::Missing("ResourceIds")),
            (
                "DescribeConnectionAliasPermissions",
                Policy::Missing("AliasId"),
            ),
            (
                "DescribeCustomWorkspaceImageImport DescribeWorkspaceImagePermissions",
                Policy::Missing("ImageId"),
            ),
            (
                "DescribeImageAssociations",
                Policy::Missing("ImageId, AssociatedResourceTypes"),
            ),
            ("DescribeTags", Policy::TagOnly),
            (
                "DescribeWorkspaceAssociations",
                Policy::Missing("WorkspaceId, AssociatedResourceTypes"),
            ),
            ("DescribeWorkspaceSnapshots", Policy::Missing("WorkspaceId")),
            ("DescribeWorkspacesPoolSessions", Policy::Missing("PoolId")),
            (
                "GetAgenticAccountSetup",
                Policy::Custom(
                    "Requires account setup state, with no reviewed account-scoped resource identity contract.",
                ),
            ),
            (
                "GetAgenticContext",
                Policy::Custom(
                    "Requires a caller-supplied agentic context identifier not produced by a reviewed inventory root.",
                ),
            ),
            (
                "GetAgenticWorkspaceConfiguration",
                Policy::Custom(
                    "Requires workspace configuration context not emitted by a reviewed complete workspace binding.",
                ),
            ),
            (
                "ListAgentEnforcedPolicies",
                Policy::Custom(
                    "Requires a reviewed account/workspace parent binding for policy enumeration; none is available.",
                ),
            ),
            (
                "ListAvailableManagementCidrRanges",
                Policy::Missing("ManagementCidrRangeConstraint"),
            ),
            (
                "ListSupportedModels",
                Policy::Custom(
                    "Returns model reference metadata without a workspace resource identity; no inventory policy is approved.",
                ),
            ),
            (
                "ListWorkspaceEnforcedPolicies",
                Policy::Custom(
                    "Requires a reviewed workspace parent binding for policy enumeration; none is available.",
                ),
            ),
        ],
    )
}
