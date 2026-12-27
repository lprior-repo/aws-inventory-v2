use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeProfilingGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("profilingGroupName", "ListProfilingGroups", "name")?,
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("profilingGroup", "arn", None)?
            },
        ),
        (
            "ListProfilingGroups",
            OperationOverlay {
                fixed: [(path("includeDescription")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("profilingGroups", "arn", Some(("nextToken", "nextToken")))?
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

reviewed_deferrals! {
    "GetFindingsReportAccountSummary" => Output("reportSummaries", "Returns a list of FindingsReportSummary objects that contain analysis results for all profiling groups in your AWS account."),
}
