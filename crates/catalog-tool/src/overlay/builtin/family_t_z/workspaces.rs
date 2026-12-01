use super::{extra_plans, reviewed, workspaces_plans_1};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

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
                DenyReason::Mutating,
                &[
                    "AcceptAccountLinkInvitation",
                    "AssociateAccountModels",
                    "AssociateAgentEnforcedPolicy",
                    "AssociateConnectionAlias",
                    "AssociateIpGroups",
                    "AssociateWorkspaceAgenticConnectors",
                    "AssociateWorkspaceAgenticContexts",
                    "AssociateWorkspaceApplication",
                    "AssociateWorkspaceEnforcedPolicy",
                    "AssociateWorkspaceModels",
                    "AuthorizeIpRules",
                    "CreateAccountLinkInvitation",
                    "CreateAgentEnforcedPolicy",
                    "CreateAgenticContext",
                    "CreateAgenticPersonaConfiguration",
                    "CreateConnectClientAddIn",
                    "CreateConnectionAlias",
                    "CreateIpGroup",
                    "CreateStandbyWorkspaces",
                    "CreateTags",
                    "CreateUpdatedWorkspaceImage",
                    "CreateWorkspaceBundle",
                    "CreateWorkspaceEnforcedPolicy",
                    "CreateWorkspaceImage",
                    "CreateWorkspaces",
                    "CreateWorkspacesPool",
                    "DeleteAccountLinkInvitation",
                    "DeleteAgentEnforcedPolicy",
                    "DeleteAgenticContext",
                    "DeleteAgenticPersonaConfiguration",
                    "DeleteClientBranding",
                    "DeleteConnectClientAddIn",
                    "DeleteConnectionAlias",
                    "DeleteIpGroup",
                    "DeleteTags",
                    "DeleteWorkspaceBundle",
                    "DeleteWorkspaceEnforcedPolicy",
                    "DeleteWorkspaceImage",
                    "DeployWorkspaceApplications",
                    "DeregisterWorkspaceDirectory",
                    "DisassociateAccountModels",
                    "DisassociateConnectionAlias",
                    "DisassociateIpGroups",
                    "DisassociateWorkspaceAgenticConnectors",
                    "DisassociateWorkspaceAgenticContexts",
                    "DisassociateWorkspaceApplication",
                    "DisassociateWorkspaceModels",
                    "ImportClientBranding",
                    "ImportCustomWorkspaceImage",
                    "ImportWorkspaceImage",
                    "MigrateWorkspace",
                    "ModifyAccount",
                    "ModifyCertificateBasedAuthProperties",
                    "ModifyClientProperties",
                    "ModifyEndpointEncryptionMode",
                    "ModifySamlProperties",
                    "ModifySelfservicePermissions",
                    "ModifyStreamingProperties",
                    "ModifyWorkspaceAccessProperties",
                    "ModifyWorkspaceCreationProperties",
                    "ModifyWorkspaceProperties",
                    "ModifyWorkspaceState",
                    "RebootWorkspaces",
                    "RebuildWorkspaces",
                    "RegisterWorkspaceDirectory",
                    "RejectAccountLinkInvitation",
                    "RestoreWorkspace",
                    "RevokeIpRules",
                    "StartAgenticAccountSetup",
                    "StartWorkspaces",
                    "StartWorkspacesPool",
                    "StopWorkspaces",
                    "StopWorkspacesPool",
                    "TerminateWorkspaces",
                    "TerminateWorkspacesPool",
                    "TerminateWorkspacesPoolSession",
                    "UpdateAgenticConnectorActivationStatus",
                    "UpdateConnectClientAddIn",
                    "UpdateConnectionAliasPermission",
                    "UpdateRulesOfIpGroup",
                    "UpdateWorkspaceBundle",
                    "UpdateWorkspaceImagePermission",
                    "UpdateWorkspacesPool"
                ],
            ),
        ],
        &[
            (
                "Requires explicit agent-policy identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetAgentEnforcedPolicy"
                ],
            ),
            (
                "Requires explicit runtime identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetAgentRuntime"
                ],
            ),
            (
                "Requires explicit connector identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetAgenticConnector"
                ],
            ),
            (
                "Requires explicit context identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetAgenticContextMetadata"
                ],
            ),
            (
                "Requires explicit persona configuration identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetAgenticPersonaConfiguration"
                ],
            ),
            (
                "Requires explicit model identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetModel"
                ],
            ),
            (
                "Requires explicit workspace-policy identifiers; no reviewed inventory enumeration supplies the full request binding.",
                &[
                    "BatchGetWorkspaceEnforcedPolicy"
                ],
            ),
            (
                "Missing executable inventory binding for Name, SourceImageId, SourceRegion: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "CopyWorkspaceImage"
                ],
            ),
            (
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
                &[
                    "DescribeAccount",
                    "DescribeAccountModifications",
                    "DescribeWorkspacesConnectionStatus"
                ],
            ),
            (
                "Missing executable inventory binding for ApplicationId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeApplicationAssociations"
                ],
            ),
            (
                "Missing executable inventory binding for BundleId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeBundleAssociations"
                ],
            ),
            (
                "Missing executable inventory binding for ResourceId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeClientBranding",
                    "DescribeConnectClientAddIns"
                ],
            ),
            (
                "Missing executable inventory binding for ResourceIds: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeClientProperties"
                ],
            ),
            (
                "Missing executable inventory binding for AliasId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeConnectionAliasPermissions"
                ],
            ),
            (
                "Missing executable inventory binding for ImageId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeCustomWorkspaceImageImport",
                    "DescribeWorkspaceImagePermissions"
                ],
            ),
            (
                "Missing executable inventory binding for ImageId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeImageAssociations"
                ],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &[
                    "DescribeTags"
                ],
            ),
            (
                "Missing executable inventory binding for WorkspaceId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeWorkspaceAssociations"
                ],
            ),
            (
                "Missing executable inventory binding for WorkspaceId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeWorkspaceSnapshots"
                ],
            ),
            (
                "Missing executable inventory binding for PoolId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeWorkspacesPoolSessions"
                ],
            ),
            (
                "Requires account setup state, with no reviewed account-scoped resource identity contract.",
                &[
                    "GetAgenticAccountSetup"
                ],
            ),
            (
                "Requires a caller-supplied agentic context identifier not produced by a reviewed inventory root.",
                &[
                    "GetAgenticContext"
                ],
            ),
            (
                "Requires workspace configuration context not emitted by a reviewed complete workspace binding.",
                &[
                    "GetAgenticWorkspaceConfiguration"
                ],
            ),
            (
                "Requires a reviewed account/workspace parent binding for policy enumeration; none is available.",
                &[
                    "ListAgentEnforcedPolicies"
                ],
            ),
            (
                "Missing executable inventory binding for ManagementCidrRangeConstraint: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "ListAvailableManagementCidrRanges"
                ],
            ),
            (
                "Returns model reference metadata without a workspace resource identity; no inventory policy is approved.",
                &[
                    "ListSupportedModels"
                ],
            ),
            (
                "Requires a reviewed workspace parent binding for policy enumeration; none is available.",
                &[
                    "ListWorkspaceEnforcedPolicies"
                ],
            ),
        ],
    )
}
