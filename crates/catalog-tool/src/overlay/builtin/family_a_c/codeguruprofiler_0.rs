use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeProfilingGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("profilingGroupName")?,
                    Binding::From {
                        operation: name("ListProfilingGroups")?,
                        path: path("name")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "profilingGroup",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetFindingsReportAccountSummary",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is reportSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of FindingsReportSummary objects that contain analysis results for all profiling groups in your AWS account.",
            ),
        ),
        (
            "ListProfilingGroups",
            OperationOverlay {
                fixed: [(path("includeDescription")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "profilingGroups",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddNotificationChannels",
    "BatchGetFrameMetricData",
    "ConfigureAgent",
    "CreateProfilingGroup",
    "DeleteProfilingGroup",
    "GetNotificationConfiguration",
    "GetPolicy",
    "GetProfile",
    "GetRecommendations",
    "ListFindingsReports",
    "ListProfileTimes",
    "ListTagsForResource",
    "PostAgentProfile",
    "PutPermission",
    "RemoveNotificationChannel",
    "RemovePermission",
    "SubmitFeedback",
    "TagResource",
    "UntagResource",
    "UpdateProfilingGroup",
];
