use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("BatchGetBuildBatches", denied(DenyReason::Secret)),
        ("BatchGetBuilds", denied(DenyReason::Secret)),
        ("BatchGetProjects", denied(DenyReason::Secret)),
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
            "StartSandbox",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sandbox; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Starts a sandbox.",
            ),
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
