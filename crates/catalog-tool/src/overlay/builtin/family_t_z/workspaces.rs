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
        ],
        &[(
            DenyReason::Mutating,
            &[
                "AcceptAccountLinkInvitation",
                "AssociateConnectionAlias",
                "AssociateIpGroups",
                "AssociateWorkspaceApplication",
                "AuthorizeIpRules",
                "CreateAccountLinkInvitation",
                "CreateConnectClientAddIn",
                "CreateConnectionAlias",
                "CreateIpGroup",
                "CreateStandbyWorkspaces",
                "CreateTags",
                "CreateUpdatedWorkspaceImage",
                "CreateWorkspaceBundle",
                "CreateWorkspaceImage",
                "CreateWorkspaces",
                "CreateWorkspacesPool",
                "DeleteAccountLinkInvitation",
                "DeleteClientBranding",
                "DeleteConnectClientAddIn",
                "DeleteConnectionAlias",
                "DeleteIpGroup",
                "DeleteTags",
                "DeleteWorkspaceBundle",
                "DeleteWorkspaceImage",
                "DeployWorkspaceApplications",
                "DeregisterWorkspaceDirectory",
                "DisassociateConnectionAlias",
                "DisassociateIpGroups",
                "DisassociateWorkspaceApplication",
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
                "StartWorkspaces",
                "StartWorkspacesPool",
                "StopWorkspaces",
                "StopWorkspacesPool",
                "TerminateWorkspaces",
                "TerminateWorkspacesPool",
                "TerminateWorkspacesPoolSession",
                "UpdateConnectClientAddIn",
                "UpdateConnectionAliasPermission",
                "UpdateRulesOfIpGroup",
                "UpdateWorkspaceBundle",
                "UpdateWorkspaceImagePermission",
                "UpdateWorkspacesPool",
            ],
        )],
        &[
            (
                "Missing executable inventory binding for Name, SourceImageId, SourceRegion: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["CopyWorkspaceImage"],
            ),
            (
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
                &[
                    "DescribeAccount",
                    "DescribeAccountModifications",
                    "DescribeWorkspacesConnectionStatus",
                ],
            ),
            (
                "Missing executable inventory binding for ApplicationId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeApplicationAssociations"],
            ),
            (
                "Missing executable inventory binding for BundleId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeBundleAssociations"],
            ),
            (
                "Missing executable inventory binding for ResourceId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeClientBranding", "DescribeConnectClientAddIns"],
            ),
            (
                "Missing executable inventory binding for ResourceIds: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeClientProperties"],
            ),
            (
                "Missing executable inventory binding for AliasId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeConnectionAliasPermissions"],
            ),
            (
                "Missing executable inventory binding for ImageId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "DescribeCustomWorkspaceImageImport",
                    "DescribeWorkspaceImagePermissions",
                ],
            ),
            (
                "Missing executable inventory binding for ImageId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeImageAssociations"],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &["DescribeTags"],
            ),
            (
                "Missing executable inventory binding for WorkspaceId, AssociatedResourceTypes: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeWorkspaceAssociations"],
            ),
            (
                "Missing executable inventory binding for WorkspaceId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeWorkspaceSnapshots"],
            ),
            (
                "Missing executable inventory binding for PoolId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeWorkspacesPoolSessions"],
            ),
            (
                "Missing executable inventory binding for ManagementCidrRangeConstraint: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListAvailableManagementCidrRanges"],
            ),
        ],
    )
}
