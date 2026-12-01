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
                ..read(
                    "app",
                    Identity::Arn(path("appArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                ..read(
                    "branch",
                    Identity::Arn(path("branchArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                ..read(
                    "apps",
                    Identity::Arn(path("appArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "branches",
                    Identity::Arn(path("branchArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "domainAssociations",
                    Identity::Arn(path("domainAssociationArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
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
