use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApp",
            deferred_missing_binding(&["name"], "Creates a new Amplify app."),
        ),
        (
            "CreateBackendEnvironment",
            deferred_missing_binding(
                &["appId", "environmentName"],
                "Creates a new backend environment for an Amplify app. This API is available only to Amplify Gen 1 applications where the backend is created using Amplify Studio or the Amplify command line interface (CLI). This API isn’t…",
            ),
        ),
        (
            "CreateBranch",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Creates a new branch for an Amplify app.",
            ),
        ),
        (
            "CreateDeployment",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Creates a deployment for a manually deployed Amplify app. Manually deployed apps are not connected to a Git repository. The maximum duration between the CreateDeployment call and the StartDeployment call cannot exceed 8 hours. If…",
            ),
        ),
        (
            "CreateDomainAssociation",
            deferred_missing_binding(
                &["appId", "domainName", "subDomainSettings"],
                "Creates a new domain association for an Amplify app. This action associates a custom domain with the Amplify app",
            ),
        ),
        (
            "CreateWebhook",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Creates a new webhook on an Amplify app.",
            ),
        ),
        (
            "DeleteApp",
            deferred_missing_binding(
                &["appId"],
                "Deletes an existing Amplify app specified by an app ID.",
            ),
        ),
        (
            "DeleteBackendEnvironment",
            deferred_missing_binding(
                &["appId", "environmentName"],
                "Deletes a backend environment for an Amplify app. This API is available only to Amplify Gen 1 applications where the backend is created using Amplify Studio or the Amplify command line interface (CLI). This API isn’t available to…",
            ),
        ),
        (
            "DeleteBranch",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Deletes a branch for an Amplify app.",
            ),
        ),
        (
            "DeleteDomainAssociation",
            deferred_missing_binding(
                &["appId", "domainName"],
                "Deletes a domain association for an Amplify app.",
            ),
        ),
        (
            "DeleteJob",
            deferred_missing_binding(
                &["appId", "branchName", "jobId"],
                "Deletes a job for a branch of an Amplify app.",
            ),
        ),
        (
            "DeleteWebhook",
            deferred_missing_binding(&["webhookId"], "Deletes a webhook."),
        ),
        (
            "GenerateAccessLogs",
            deferred_missing_binding(
                &["domainName", "appId"],
                "Returns the website access logs for a specific time range using a presigned URL.",
            ),
        ),
        ("GetApp", denied(DenyReason::Secret)),
        (
            "GetArtifactUrl",
            deferred_missing_binding(
                &["artifactId"],
                "Returns the artifact info that corresponds to an artifact id.",
            ),
        ),
        (
            "GetBackendEnvironment",
            deferred_missing_binding(
                &["appId", "environmentName"],
                "Returns a backend environment for an Amplify app. This API is available only to Amplify Gen 1 applications where the backend is created using Amplify Studio or the Amplify command line interface (CLI). This API isn’t available to…",
            ),
        ),
        ("GetBranch", denied(DenyReason::Secret)),
        (
            "GetDomainAssociation",
            deferred_missing_binding(
                &["appId", "domainName"],
                "Returns the domain information for an Amplify app.",
            ),
        ),
        (
            "GetJob",
            deferred_missing_binding(
                &["appId", "branchName", "jobId"],
                "Returns a job for a branch of an Amplify app.",
            ),
        ),
        (
            "GetWebhook",
            deferred_missing_binding(
                &["webhookId"],
                "Returns the webhook information that corresponds to a specified webhook ID.",
            ),
        ),
        (
            "ListApps",
            OperationOverlay {
                tags: Some(path("tags")?),
                exclude_response_members: vec![
                    path("apps.environmentVariables")?,
                    path("apps.autoBranchCreationConfig.environmentVariables")?,
                    path("apps.basicAuthCredentials")?,
                    path("apps.autoBranchCreationConfig.basicAuthCredentials")?,
                    path("apps.customHeaders")?,
                ],
                queryable: vec![path("appArn")?, path("appId")?],
                ..read(
                    "apps",
                    Identity::Arn(path("appArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListArtifacts",
            deferred_missing_binding(
                &["appId", "branchName", "jobId"],
                "Returns a list of end-to-end testing artifacts for a specified app, branch, and job. To return the build artifacts, use the GetJob API. For more information about Amplify testing support, see Setting up end-to-end Cypress tests…",
            ),
        ),
        (
            "ListBackendEnvironments",
            deferred_missing_binding(
                &["appId"],
                "Lists the backend environments for an Amplify app. This API is available only to Amplify Gen 1 applications where the backend is created using Amplify Studio or the Amplify command line interface (CLI). This API isn’t available…",
            ),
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
                    path("branches.environmentVariables")?,
                    path("branches.basicAuthCredentials")?,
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
        (
            "ListJobs",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Lists the jobs for a branch of an Amplify app.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of tags for a specified Amazon Resource Name (ARN).",
            ),
        ),
        ("ListWebhooks", denied(DenyReason::Secret)),
        (
            "StartDeployment",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Starts a deployment for a manually deployed app. Manually deployed apps are not connected to a Git repository. The maximum duration between the CreateDeployment call and the StartDeployment call cannot exceed 8 hours. If the…",
            ),
        ),
        (
            "StartJob",
            deferred_missing_binding(
                &["appId", "branchName", "jobType"],
                "Starts a new job for a branch of an Amplify app.",
            ),
        ),
        (
            "StopJob",
            deferred_missing_binding(
                &["appId", "branchName", "jobId"],
                "Stops a job that is in progress for a branch of an Amplify app.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Tags the resource with a tag key and value.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Untags a resource with a specified Amazon Resource Name (ARN).",
            ),
        ),
        (
            "UpdateApp",
            deferred_missing_binding(&["appId"], "Updates an existing Amplify app."),
        ),
        (
            "UpdateBranch",
            deferred_missing_binding(
                &["appId", "branchName"],
                "Updates a branch for an Amplify app.",
            ),
        ),
        (
            "UpdateDomainAssociation",
            deferred_missing_binding(
                &["appId", "domainName"],
                "Creates a new domain association for an Amplify app.",
            ),
        ),
        (
            "UpdateWebhook",
            deferred_missing_binding(&["webhookId"], "Updates a webhook."),
        ),
    ])
}
