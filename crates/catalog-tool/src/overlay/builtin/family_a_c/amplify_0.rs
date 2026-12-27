use super::support::*;

plans! { part_0 {
    ("GetApp", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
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
        }),
    ("GetBranch", OperationOverlay {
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
        }),
    ("ListApps", OperationOverlay {
            exclude_response_members: vec![
                path("apps.basicAuthCredentials")?,
                path("apps.buildSpec")?,
                path("apps.autoBranchCreationConfig.basicAuthCredentials")?,
                path("apps.autoBranchCreationConfig.buildSpec")?,
                path("apps.environmentVariables")?,
                path("apps.autoBranchCreationConfig.environmentVariables")?,
            ],
            ..super::regional_arn("apps", "appArn", Some(("nextToken", "nextToken")))?
        }),
    ("ListBranches", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
            tags: Some(path("tags")?),
            exclude_response_members: vec![
                path("branches.basicAuthCredentials")?,
                path("branches.buildSpec")?,
                path("branches.environmentVariables")?,
            ],
            queryable: vec![path("branchArn")?, path("branchName")?],
            ..super::regional_arn("branches", "branchArn", Some(("nextToken", "nextToken")))?
        }),
    ("ListDomainAssociations", project!(
            super::regional_arn("domainAssociations", "domainAssociationArn", Some(("nextToken", "nextToken")))?, ["domainAssociationArn", "domainName"],
            expand: from_binding("appId", "ListApps", "appId")?)),
    ("ListWebhooks", denied(DenyReason::Secret)),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CreateApp, CreateBackendEnvironment, CreateBranch, CreateDeployment, CreateDomainAssociation,
    CreateWebhook, DeleteApp, DeleteBackendEnvironment, DeleteBranch, DeleteDomainAssociation,
    DeleteJob, DeleteWebhook, GenerateAccessLogs, GetArtifactUrl, GetBackendEnvironment,
    GetDomainAssociation, GetJob, GetWebhook, ListArtifacts, ListBackendEnvironments, ListJobs,
    ListTagsForResource, StartDeployment, StartJob, StopJob, TagResource, UntagResource, UpdateApp,
    UpdateBranch, UpdateDomainAssociation, UpdateWebhook,
}
