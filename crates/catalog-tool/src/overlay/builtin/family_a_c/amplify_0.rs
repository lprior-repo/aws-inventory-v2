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
                exclude_response_members: vec![
                    path("branches.basicAuthCredentials")?,
                    path("branches.buildSpec")?,
                    path("branches.environmentVariables")?,
                ],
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
            deferred_missing_binding(
                &["appId"],
                "Returns the domain associations for an Amplify app.",
            ),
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
        (
            "ListWebhooks",
            deferred_missing_binding(&["appId"], "Returns a list of webhooks for an Amplify app."),
        ),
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
