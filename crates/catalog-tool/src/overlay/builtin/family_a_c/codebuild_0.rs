use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("BatchGetBuildBatches", denied(DenyReason::Secret)),
        ("BatchGetBuilds", denied(DenyReason::Secret)),
        ("BatchGetProjects", denied(DenyReason::Secret)),
        key_listing("ListBuildBatches", "ids", "$", "nextToken")?,
        key_listing("ListBuilds", "ids", "$", "nextToken")?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCommandExecutionsForSandbox",
            denied(DenyReason::Content),
        ),
        key_listing("ListFleets", "fleets", "$", "nextToken")?,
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
        arn_listing("ListReportGroups", "reportGroups", "$", "nextToken")?,
        arn_listing("ListReports", "reports", "$", "nextToken")?,
        key_listing("ListSandboxes", "ids", "$", "nextToken")?,
        (
            "ListSourceCredentials",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("sourceCredentialsInfos", "arn", None)?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateProjectVisibility",
        deferred_missing_binding(
            &["projectArn", "projectVisibility"],
            "Changes the public visibility for a project. The project's build results, logs, and artifacts are available to the general public. For more information, see Public build projects in the CodeBuild User Guide . The following should…",
        ),
    )])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchDeleteBuilds",
    "BatchGetCommandExecutions",
    "BatchGetFleets",
    "BatchGetReportGroups",
    "BatchGetReports",
    "BatchGetSandboxes",
    "CreateFleet",
    "CreateProject",
    "CreateReportGroup",
    "CreateWebhook",
    "DeleteBuildBatch",
    "DeleteFleet",
    "DeleteProject",
    "DeleteReport",
    "DeleteReportGroup",
    "DeleteResourcePolicy",
    "DeleteSourceCredentials",
    "DeleteWebhook",
    "DescribeCodeCoverages",
    "DescribeTestCases",
    "GetReportGroupTrend",
    "GetResourcePolicy",
    "ImportSourceCredentials",
    "InvalidateProjectCache",
    "ListBuildsForProject",
    "ListSandboxesForProject",
    "PutResourcePolicy",
    "StartBuild",
    "StartBuildBatch",
    "StartCommandExecution",
    "StartSandboxConnection",
    "StopBuild",
    "StopBuildBatch",
    "StopSandbox",
    "UpdateFleet",
    "UpdateProject",
    "UpdateReportGroup",
    "UpdateWebhook",
];

reviewed_deferrals! {
    "ListBuildBatchesForProject" => Output("ids", "Retrieves the identifiers of the build batches for a specific project."),
    "ListCuratedEnvironmentImages" => Output("platforms", "Gets information about Docker images that are managed by CodeBuild."),
    "ListReportsForReportGroup" => Requires(&["reportGroupArn"], "Returns a list of ARNs for the reports that belong to a ReportGroup ."),
    "ListSharedProjects" => Output("projects", "Gets a list of projects that are shared with other Amazon Web Services accounts or users."),
    "ListSharedReportGroups" => Output("reportGroups", "Gets a list of report groups that are shared with other Amazon Web Services accounts or users."),
    "RetryBuild" => Output("build", "Restarts a build."),
    "RetryBuildBatch" => Output("buildBatch", "Restarts a failed batch build. Only batch builds that have failed can be retried."),
    "StartSandbox" => Output("sandbox", "Starts a sandbox."),
}
