use super::support::*;

plans! { part_0 {
    ("DescribeProfilingGroup", arn_expanded_tagged("profilingGroup", "arn", None, &["arn"], ("profilingGroupName", "ListProfilingGroups", "name"), "tags")?),
    ("ListProfilingGroups", project!(
            super::regional_arn("profilingGroups", "arn", NEXT_TOKEN)?, ["arn"],
            fixed: fixed_flag("includeDescription", true)?,
            tags: Some(path("tags")?))),
}}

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
