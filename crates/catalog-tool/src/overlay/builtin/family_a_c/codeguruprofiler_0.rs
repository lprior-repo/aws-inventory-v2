use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddNotificationChannels",
            deferred_missing_binding(
                &["profilingGroupName", "channels"],
                "Add up to 2 anomaly notifications channels for a profiling group.",
            ),
        ),
        (
            "BatchGetFrameMetricData",
            deferred_missing_binding(
                &["profilingGroupName"],
                "Returns the time series of values for a requested list of frame metrics from a time period.",
            ),
        ),
        (
            "ConfigureAgent",
            deferred_missing_binding(
                &["profilingGroupName"],
                "Used by profiler agents to report their current state and to receive remote configuration updates. For example, ConfigureAgent can be used to tell an agent whether to profile or not and for how long to return profiling data.",
            ),
        ),
        (
            "CreateProfilingGroup",
            deferred_missing_binding(
                &["profilingGroupName", "clientToken"],
                "Creates a profiling group.",
            ),
        ),
        (
            "DeleteProfilingGroup",
            deferred_missing_binding(&["profilingGroupName"], "Deletes a profiling group."),
        ),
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
            "GetNotificationConfiguration",
            deferred_missing_binding(
                &["profilingGroupName"],
                "Get the current configuration for anomaly notifications for a profiling group.",
            ),
        ),
        (
            "GetPolicy",
            deferred_missing_binding(
                &["profilingGroupName"],
                "Returns the JSON-formatted resource-based policy on a profiling group.",
            ),
        ),
        (
            "GetProfile",
            deferred_missing_binding(
                &["profilingGroupName"],
                "Gets the aggregated profile of a profiling group for a specified time range. Amazon CodeGuru Profiler collects posted agent profiles for a profiling group into aggregated profiles. Because aggregated profiles expire over time…",
            ),
        ),
        (
            "GetRecommendations",
            deferred_missing_binding(
                &["profilingGroupName", "startTime", "endTime"],
                "Returns a list of Recommendation objects that contain recommendations for a profiling group for a given time period. A list of Anomaly objects that contains details about anomalies detected in the profiling group for the same…",
            ),
        ),
        (
            "ListFindingsReports",
            deferred_missing_binding(
                &["profilingGroupName", "startTime", "endTime"],
                "List the available reports for a given profiling group and time range.",
            ),
        ),
        (
            "ListProfileTimes",
            deferred_missing_binding(
                &["profilingGroupName", "startTime", "endTime", "period"],
                "Lists the start times of the available aggregated profiles of a profiling group for an aggregation period within the specified time range.",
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
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of the tags that are assigned to a specified resource.",
            ),
        ),
        (
            "PostAgentProfile",
            deferred_missing_binding(
                &["profilingGroupName", "agentProfile", "contentType"],
                "Submits profiling data to an aggregated profile of a profiling group. To get an aggregated profile that is created with this profiling data, use GetProfile .",
            ),
        ),
        (
            "PutPermission",
            deferred_missing_binding(
                &["profilingGroupName", "actionGroup", "principals"],
                "Adds permissions to a profiling group's resource-based policy that are provided using an action group. If a profiling group doesn't have a resource-based policy, one is created for it using the permissions in the action group and…",
            ),
        ),
        (
            "RemoveNotificationChannel",
            deferred_missing_binding(
                &["profilingGroupName", "channelId"],
                "Remove one anomaly notifications channel for a profiling group.",
            ),
        ),
        (
            "RemovePermission",
            deferred_missing_binding(
                &["profilingGroupName", "actionGroup", "revisionId"],
                "Removes permissions from a profiling group's resource-based policy that are provided using an action group. The one supported action group that can be removed is agentPermission which grants ConfigureAgent and PostAgent…",
            ),
        ),
        (
            "SubmitFeedback",
            deferred_missing_binding(
                &["profilingGroupName", "anomalyInstanceId", "type"],
                "Sends feedback to CodeGuru Profiler about whether the anomaly detected by the analysis is useful or not.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Use to assign one or more tags to a resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Use to remove one or more tags from a resource.",
            ),
        ),
        (
            "UpdateProfilingGroup",
            deferred_missing_binding(
                &["profilingGroupName", "agentOrchestrationConfig"],
                "Updates a profiling group.",
            ),
        ),
    ])
}
