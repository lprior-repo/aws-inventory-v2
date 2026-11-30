use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![];
    policy::finish(
        "grafana",
        approved,
        DEFERRED,
        "ListPermissions and ListWorkspaceServiceAccounts require WorkspaceId, but ListWorkspaces is denied because workspace responses may contain grafanaToken. ListWorkspaceServiceAccountTokens requires both WorkspaceId and ServiceAccountId, has no callable parent chain, and exposes token metadata. ListVersions is an AWS-managed Grafana software-version catalog, not account-owned inventory.",
            &[
                (policy::DenyReason::Mutating, MUTATING),
                (policy::DenyReason::Secret, SECRET),
            ],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeWorkspaceAuthentication",
    "DescribeWorkspaceConfiguration",
    "ListPermissions",
    "ListTagsForResource",
    "ListVersions",
    "ListWorkspaceServiceAccountTokens",
    "ListWorkspaceServiceAccounts",
];

const MUTATING: &[&str] = &[
    "AssociateLicense",
    "CreateWorkspace",
    "CreateWorkspaceApiKey",
    "CreateWorkspaceServiceAccount",
    "CreateWorkspaceServiceAccountToken",
    "DeleteWorkspace",
    "DeleteWorkspaceApiKey",
    "DeleteWorkspaceServiceAccount",
    "DeleteWorkspaceServiceAccountToken",
    "DisassociateLicense",
    "TagResource",
    "UntagResource",
    "UpdatePermissions",
    "UpdateWorkspace",
    "UpdateWorkspaceAuthentication",
    "UpdateWorkspaceConfiguration",
];

const SECRET: &[&str] = &["DescribeWorkspace", "ListWorkspaces"];
