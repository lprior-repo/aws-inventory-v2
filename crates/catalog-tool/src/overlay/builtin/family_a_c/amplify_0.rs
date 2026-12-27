service_policy! { "amplify";
    calls plans [
        ("GetApp", project!(
                super::regional_arn("app", "appArn", None)?, ["appId"],
                exclude: paths(&["app.basicAuthCredentials", "app.buildSpec", "app.autoBranchCreationConfig.basicAuthCredentials", "app.autoBranchCreationConfig.buildSpec", "app.environmentVariables", "app.autoBranchCreationConfig.environmentVariables"])?,
                expand: from_binding("appId", "ListApps", "appId")?)),
        ("GetBranch", project!(
                super::regional_arn("branch", "branchArn", None)?, [],
                exclude: paths(&["branch.basicAuthCredentials", "branch.buildSpec", "branch.environmentVariables"])?,
                expand: bindings(&[
                    ("appId", "ListApps", "appId"),
                    ("branchName", "ListBranches", "branchName"),
                ])?)),
        ("ListApps", project!(
                super::regional_arn("apps", "appArn", NEXT_TOKEN)?, [],
                exclude: paths(&["apps.basicAuthCredentials", "apps.buildSpec", "apps.autoBranchCreationConfig.basicAuthCredentials", "apps.autoBranchCreationConfig.buildSpec", "apps.environmentVariables", "apps.autoBranchCreationConfig.environmentVariables"])?)),
        ("ListBranches", project!(
                super::regional_arn("branches", "branchArn", NEXT_TOKEN)?, ["branchArn", "branchName"],
                exclude: paths(&["branches.basicAuthCredentials", "branches.buildSpec", "branches.environmentVariables"])?,
                expand: from_binding("appId", "ListApps", "appId")?,
                tags: Some(path("tags")?))),
        ("ListDomainAssociations", arn_expanded("domainAssociations", "domainAssociationArn", NEXT_TOKEN, &["domainAssociationArn", "domainName"], ("appId", "ListApps", "appId"))?),
        ("ListWebhooks", denied(DenyReason::Secret)),
    ]
    model [
        CreateApp, CreateBackendEnvironment, CreateBranch, CreateDeployment, CreateDomainAssociation,
        CreateWebhook, DeleteApp, DeleteBackendEnvironment, DeleteBranch, DeleteDomainAssociation,
        DeleteJob, DeleteWebhook, GenerateAccessLogs, GetArtifactUrl, GetBackendEnvironment,
        GetDomainAssociation, GetJob, GetWebhook, ListArtifacts, ListBackendEnvironments, ListJobs,
        ListTagsForResource, StartDeployment, StartJob, StopJob, TagResource, UntagResource, UpdateApp,
        UpdateBranch, UpdateDomainAssociation, UpdateWebhook,
    ]
}
