use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetApp",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("appId")?],
                exclude_response_members: vec![
                    path("app.basicAuthCredentials")?,
                    path("app.buildSpec")?,
                    path("app.autoBranchCreationConfig.basicAuthCredentials")?,
                    path("app.autoBranchCreationConfig.buildSpec")?,
                    path("app.environmentVariables")?,
                    path("app.autoBranchCreationConfig.environmentVariables")?,
                ],
                ..super::regional_arn("app", "appArn", None)?
            },
        ),
        (
            "GetBranch",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("appId")?,
                        Binding::From {
                            operation: name("ListApps")?,
                            path: path("appId")?,
                        },
                    ),
                    (
                        path("branchName")?,
                        Binding::From {
                            operation: name("ListBranches")?,
                            path: path("branchName")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                exclude_response_members: vec![
                    path("branch.basicAuthCredentials")?,
                    path("branch.buildSpec")?,
                    path("branch.environmentVariables")?,
                ],
                ..super::regional_arn("branch", "branchArn", None)?
            },
        ),
        (
            "ListApps",
            OperationOverlay {
                exclude_response_members: vec![
                    path("apps.basicAuthCredentials")?,
                    path("apps.buildSpec")?,
                    path("apps.autoBranchCreationConfig.basicAuthCredentials")?,
                    path("apps.autoBranchCreationConfig.buildSpec")?,
                    path("apps.environmentVariables")?,
                    path("apps.autoBranchCreationConfig.environmentVariables")?,
                ],
                ..super::regional_arn("apps", "appArn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListBranches",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                exclude_response_members: vec![
                    path("branches.basicAuthCredentials")?,
                    path("branches.buildSpec")?,
                    path("branches.environmentVariables")?,
                ],
                queryable: vec![path("branchArn")?, path("branchName")?],
                ..super::regional_arn("branches", "branchArn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListDomainAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("domainAssociationArn")?, path("domainName")?],
                ..super::regional_arn(
                    "domainAssociations",
                    "domainAssociationArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        ("ListWebhooks", denied(DenyReason::Secret)),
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
    "ListJobs",
    "ListTagsForResource",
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
