use super::support::*;

plans! { part_0 {
    ("GetApp", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
            queryable: vec![path("appId")?],
            exclude_response_members: paths(&["app.basicAuthCredentials", "app.buildSpec", "app.autoBranchCreationConfig.basicAuthCredentials", "app.autoBranchCreationConfig.buildSpec", "app.environmentVariables", "app.autoBranchCreationConfig.environmentVariables"])?,
            ..super::regional_arn("app", "appArn", None)?
        }),
    ("GetBranch", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: bindings(&[
                ("appId", "ListApps", "appId"),
                ("branchName", "ListBranches", "branchName"),
            ])?,
            exclude_response_members: paths(&["branch.basicAuthCredentials", "branch.buildSpec", "branch.environmentVariables"])?,
            ..super::regional_arn("branch", "branchArn", None)?
        }),
    ("ListApps", OperationOverlay {
            exclude_response_members: paths(&["apps.basicAuthCredentials", "apps.buildSpec", "apps.autoBranchCreationConfig.basicAuthCredentials", "apps.autoBranchCreationConfig.buildSpec", "apps.environmentVariables", "apps.autoBranchCreationConfig.environmentVariables"])?,
            ..super::regional_arn("apps", "appArn", NEXT_TOKEN)?
        }),
    ("ListBranches", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
            tags: Some(path("tags")?),
            exclude_response_members: paths(&["branches.basicAuthCredentials", "branches.buildSpec", "branches.environmentVariables"])?,
            queryable: vec![path("branchArn")?, path("branchName")?],
            ..super::regional_arn("branches", "branchArn", NEXT_TOKEN)?
        }),
    ("ListDomainAssociations", arn_expanded("domainAssociations", "domainAssociationArn", NEXT_TOKEN, &["domainAssociationArn", "domainName"], ("appId", "ListApps", "appId"))?),
    ("ListWebhooks", denied(DenyReason::Secret)),
}}

model_deferrals! { pub(super),
    CreateApp, CreateBackendEnvironment, CreateBranch, CreateDeployment, CreateDomainAssociation,
    CreateWebhook, DeleteApp, DeleteBackendEnvironment, DeleteBranch, DeleteDomainAssociation,
    DeleteJob, DeleteWebhook, GenerateAccessLogs, GetArtifactUrl, GetBackendEnvironment,
    GetDomainAssociation, GetJob, GetWebhook, ListArtifacts, ListBackendEnvironments, ListJobs,
    ListTagsForResource, StartDeployment, StartJob, StopJob, TagResource, UntagResource, UpdateApp,
    UpdateBranch, UpdateDomainAssociation, UpdateWebhook,
}
