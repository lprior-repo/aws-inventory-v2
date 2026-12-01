use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "BatchGetRumMetricDefinitions",
            "Required selectors AppMonitorName, Destination are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members MetricDefinitions, NextToken. Pinned purpose: Retrieves the list of metrics and dimensions that a RUM app monitor is sending to a single destination.",
        ),
        (
            "GetAppMonitor",
            "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppMonitor. Pinned purpose: Retrieves the complete configuration information for one app monitor.",
        ),
        (
            "GetAppMonitorData",
            "Required selectors Name, TimeRange are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Events, NextToken. Pinned purpose: Retrieves the raw performance events that RUM has collected from your web application, so that you can do your own processing or analysis of this data.",
        ),
        (
            "GetResourcePolicy",
            "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PolicyDocument, PolicyRevisionId. Pinned purpose: Use this operation to retrieve information about a resource-based policy that is attached to an app monitor.",
        ),
        (
            "ListRumMetricsDestinations",
            "Required selectors AppMonitorName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Destinations, NextToken. Pinned purpose: Returns a list of destinations that you have created to receive RUM extended metrics, for the specified app monitor. For more information about extended metrics, see AddRumMetrics .",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Displays the tags associated with a CloudWatch RUM resource.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "BatchCreateRumMetricDefinitions",
            "BatchDeleteRumMetricDefinitions",
            "CreateAppMonitor",
            "DeleteAppMonitor",
            "DeleteResourcePolicy",
            "DeleteRumMetricsDestination",
            "PutResourcePolicy",
            "PutRumEvents",
            "PutRumMetricsDestination",
            "TagResource",
            "UntagResource",
            "UpdateAppMonitor",
            "UpdateRumMetricDefinition",
        ],
    )],
};
