use super::support::*;

plans! { part_0 {
    ("DescribeProfilingGroup", project!(
            super::regional_arn("profilingGroup", "arn", None)?, ["arn"],
            expand: from_binding("profilingGroupName", "ListProfilingGroups", "name")?, tags: Some(path("tags")?))),
    ("ListProfilingGroups", OperationOverlay {
            fixed: [(path("includeDescription")?, FixedValue::Boolean(true))]
                .into_iter()
                .collect(),
            tags: Some(path("tags")?),
            queryable: vec![path("arn")?],
            ..super::regional_arn("profilingGroups", "arn", Some(("nextToken", "nextToken")))?
        }),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AddNotificationChannels, BatchGetFrameMetricData, ConfigureAgent, CreateProfilingGroup,
    DeleteProfilingGroup, GetNotificationConfiguration, GetPolicy, GetProfile, GetRecommendations,
    ListFindingsReports, ListProfileTimes, ListTagsForResource, PostAgentProfile, PutPermission,
    RemoveNotificationChannel, RemovePermission, SubmitFeedback, TagResource, UntagResource,
    UpdateProfilingGroup,
}

reviewed_deferrals! {
    "GetFindingsReportAccountSummary" => Output("reportSummaries", "Returns a list of FindingsReportSummary objects that contain analysis results for all profiling groups in your AWS account."),
}
