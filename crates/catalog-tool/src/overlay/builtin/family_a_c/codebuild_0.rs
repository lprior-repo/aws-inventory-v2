use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchDeleteBuilds",
            deferred_missing_binding(&["ids"], "Deletes one or more builds."),
        ),
        ("BatchGetBuildBatches", denied(DenyReason::Secret)),
        ("BatchGetBuilds", denied(DenyReason::Secret)),
        (
            "BatchGetCommandExecutions",
            deferred_missing_binding(
                &["sandboxId", "commandExecutionIds"],
                "Gets information about the command executions.",
            ),
        ),
        (
            "BatchGetFleets",
            deferred_missing_binding(
                &["names"],
                "Gets information about one or more compute fleets.",
            ),
        ),
        ("BatchGetProjects", denied(DenyReason::Secret)),
        (
            "BatchGetReportGroups",
            deferred_missing_binding(&["reportGroupArns"], "Returns an array of report groups."),
        ),
        (
            "BatchGetReports",
            deferred_missing_binding(&["reportArns"], "Returns an array of reports."),
        ),
        (
            "BatchGetSandboxes",
            deferred_missing_binding(&["ids"], "Gets information about the sandbox status."),
        ),
        (
            "CreateFleet",
            deferred_missing_binding(
                &["name", "baseCapacity", "environmentType", "computeType"],
                "Creates a compute fleet.",
            ),
        ),
        (
            "CreateProject",
            deferred_missing_binding(
                &["name", "source", "artifacts", "environment", "serviceRole"],
                "Creates a build project.",
            ),
        ),
        (
            "CreateReportGroup",
            deferred_missing_binding(
                &["name", "type", "exportConfig"],
                "Creates a report group. A report group contains a collection of reports.",
            ),
        ),
        (
            "CreateWebhook",
            deferred_missing_binding(
                &["projectName"],
                "For an existing CodeBuild build project that has its source code stored in a GitHub or Bitbucket repository, enables CodeBuild to start rebuilding the source code every time a code change is pushed to the repository. If you…",
            ),
        ),
        (
            "DeleteBuildBatch",
            deferred_missing_binding(&["id"], "Deletes a batch build."),
        ),
        (
            "DeleteFleet",
            deferred_missing_binding(
                &["arn"],
                "Deletes a compute fleet. When you delete a compute fleet, its builds are not deleted.",
            ),
        ),
        (
            "DeleteProject",
            deferred_missing_binding(
                &["name"],
                "Deletes a build project. When you delete a project, its builds are not deleted.",
            ),
        ),
        (
            "DeleteReport",
            deferred_missing_binding(&["arn"], "Deletes a report."),
        ),
        (
            "DeleteReportGroup",
            deferred_missing_binding(
                &["arn"],
                "Deletes a report group. Before you delete a report group, you must delete its reports.",
            ),
        ),
        (
            "DeleteResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Deletes a resource policy that is identified by its resource ARN.",
            ),
        ),
        (
            "DeleteSourceCredentials",
            deferred_missing_binding(
                &["arn"],
                "Deletes a set of GitHub, GitHub Enterprise, or Bitbucket source credentials.",
            ),
        ),
        (
            "DeleteWebhook",
            deferred_missing_binding(
                &["projectName"],
                "For an existing CodeBuild build project that has its source code stored in a GitHub or Bitbucket repository, stops CodeBuild from rebuilding the source code every time a code change is pushed to the repository.",
            ),
        ),
        (
            "DescribeCodeCoverages",
            deferred_missing_binding(
                &["reportArn"],
                "Retrieves one or more code coverage reports.",
            ),
        ),
        (
            "DescribeTestCases",
            deferred_missing_binding(
                &["reportArn"],
                "Returns a list of details about test cases for a report.",
            ),
        ),
        (
            "GetReportGroupTrend",
            deferred_missing_binding(
                &["reportGroupArn", "trendField"],
                "Analyzes and accumulates test report values for the specified test reports.",
            ),
        ),
        (
            "GetResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets a resource policy that is identified by its resource ARN.",
            ),
        ),
        (
            "ImportSourceCredentials",
            deferred_missing_binding(
                &["token", "serverType", "authType"],
                "Imports the source repository credentials for an CodeBuild project that has its source code stored in a GitHub, GitHub Enterprise, GitLab, GitLab Self Managed, or Bitbucket repository.",
            ),
        ),
        (
            "InvalidateProjectCache",
            deferred_missing_binding(&["projectName"], "Resets the cache for a project."),
        ),
        (
            "ListBuildBatches",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "ids",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListBuildBatchesForProject",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ids; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the identifiers of the build batches for a specific project.",
            ),
        ),
        (
            "ListBuilds",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "ids",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListBuildsForProject",
            deferred_missing_binding(
                &["projectName"],
                "Gets a list of build identifiers for the specified build project, with each build identifier representing a single build.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCommandExecutionsForSandbox",
            denied(DenyReason::Content),
        ),
        (
            "ListCuratedEnvironmentImages",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is platforms; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets information about Docker images that are managed by CodeBuild.",
            ),
        ),
        (
            "ListFleets",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "fleets",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListProjects",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "projects",
                    Identity::Template(
                        "arn:{partition}:codebuild:{region}:{account}:project/{$}".to_owned(),
                    ),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListReportGroups",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "reportGroups",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListReports",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "reports",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListReportsForReportGroup",
            deferred_missing_binding(
                &["reportGroupArn"],
                "Returns a list of ARNs for the reports that belong to a ReportGroup .",
            ),
        ),
        (
            "ListSandboxes",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "ids",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSandboxesForProject",
            deferred_missing_binding(
                &["projectName"],
                "Gets a list of sandboxes for a given project.",
            ),
        ),
        (
            "ListSharedProjects",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is projects; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of projects that are shared with other Amazon Web Services accounts or users.",
            ),
        ),
        (
            "ListSharedReportGroups",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is reportGroups; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of report groups that are shared with other Amazon Web Services accounts or users.",
            ),
        ),
        (
            "ListSourceCredentials",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "sourceCredentialsInfos",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["policy", "resourceArn"],
                "Stores a resource policy for the ARN of a Project or ReportGroup object.",
            ),
        ),
        (
            "RetryBuild",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is build; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Restarts a build.",
            ),
        ),
        (
            "RetryBuildBatch",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is buildBatch; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Restarts a failed batch build. Only batch builds that have failed can be retried.",
            ),
        ),
        (
            "StartBuild",
            deferred_missing_binding(
                &["projectName"],
                "Starts running a build with the settings defined in the project. These setting include: how to run a build, where to get the source code, which build environment to use, which build commands to run, and where to store the build…",
            ),
        ),
        (
            "StartBuildBatch",
            deferred_missing_binding(&["projectName"], "Starts a batch build for a project."),
        ),
        (
            "StartCommandExecution",
            deferred_missing_binding(&["sandboxId", "command"], "Starts a command execution."),
        ),
        (
            "StartSandbox",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sandbox; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Starts a sandbox.",
            ),
        ),
        (
            "StartSandboxConnection",
            deferred_missing_binding(&["sandboxId"], "Starts a sandbox connection."),
        ),
        (
            "StopBuild",
            deferred_missing_binding(&["id"], "Attempts to stop running a build."),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StopBuildBatch",
            deferred_missing_binding(&["id"], "Stops a running batch build."),
        ),
        (
            "StopSandbox",
            deferred_missing_binding(&["id"], "Stops a sandbox."),
        ),
        (
            "UpdateFleet",
            deferred_missing_binding(&["arn"], "Updates a compute fleet."),
        ),
        (
            "UpdateProject",
            deferred_missing_binding(&["name"], "Changes the settings of a build project."),
        ),
        (
            "UpdateProjectVisibility",
            deferred_missing_binding(
                &["projectArn", "projectVisibility"],
                "Changes the public visibility for a project. The project's build results, logs, and artifacts are available to the general public. For more information, see Public build projects in the CodeBuild User Guide . The following should…",
            ),
        ),
        (
            "UpdateReportGroup",
            deferred_missing_binding(&["arn"], "Updates a report group."),
        ),
        (
            "UpdateWebhook",
            deferred_missing_binding(
                &["projectName"],
                "Updates the webhook associated with an CodeBuild build project. If you use Bitbucket for your repository, rotateSecret is ignored.",
            ),
        ),
    ])
}
