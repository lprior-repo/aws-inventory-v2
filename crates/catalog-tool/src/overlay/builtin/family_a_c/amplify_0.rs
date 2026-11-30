use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetApp", denied(DenyReason::Secret)),
        ("GetBranch", denied(DenyReason::Secret)),
        ("ListApps", denied(DenyReason::Secret)),
        ("ListBranches", denied(DenyReason::Secret)),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateApp",
    "CreateBackendEnvironment",
    "CreateBranch",
    "CreateDeployment",
    "CreateDomainAssociation",
    "CreateWebhook",
    "DeleteApp",
    "DeleteBackendEnvironment",
    "DeleteBranch",
    "DeleteDomainAssociation",
    "DeleteJob",
    "DeleteWebhook",
    "GenerateAccessLogs",
    "GetArtifactUrl",
    "GetBackendEnvironment",
    "GetDomainAssociation",
    "GetJob",
    "GetWebhook",
    "ListArtifacts",
    "ListBackendEnvironments",
    "ListDomainAssociations",
    "ListJobs",
    "ListTagsForResource",
    "ListWebhooks",
    "StartDeployment",
    "StartJob",
    "StopJob",
    "TagResource",
    "UntagResource",
    "UpdateApp",
    "UpdateBranch",
    "UpdateDomainAssociation",
    "UpdateWebhook",
];
