use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "networkflowmonitor", &[
    inventory!(Region "ListMonitors", "monitors", Id::Arn("monitorArn"), LowerNext,
        &["monitorArn", "monitorName", "monitorStatus"]),
    inventory!(Region "ListScopes", "scopes", Id::Arn("scopeArn"), LowerNext,
        &["scopeArn", "scopeId", "status"]),
    inventory!(Region "ListPerformanceMonitors", "monitors", Id::Key(&["monitorName"]), LowerNext,
        &["monitorName"]),
];
    deny(DenyReason::Mutating) => [
        CreateMonitor, CreatePerformanceMonitor, CreateScope, DeleteMonitor,
        DeletePerformanceMonitor, DeleteScope, StartQueryMonitorTopContributors,
        StartQueryPerformanceMonitor, StartQueryWorkloadInsightsTopContributors,
        StartQueryWorkloadInsightsTopContributorsData, StopQueryMonitorTopContributors,
        StopQueryPerformanceMonitor, StopQueryWorkloadInsightsTopContributors,
        StopQueryWorkloadInsightsTopContributorsData, TagResource, UntagResource, UpdateMonitor,
        UpdatePerformanceMonitor, UpdateScope,
    ],
    context("monitorName") => [GetMonitor],
    context("monitorName, queryId") => [
        GetQueryResultsMonitorTopContributors, GetQueryStatusMonitorTopContributors,
    ],
    context("scopeId, queryId") => [
        GetQueryResultsWorkloadInsightsTopContributors,
        GetQueryResultsWorkloadInsightsTopContributorsData,
        GetQueryStatusWorkloadInsightsTopContributors,
        GetQueryStatusWorkloadInsightsTopContributorsData,
    ],
    context("scopeId") => [GetScope],
    context("resourceArn") => [ListTagsForResource],
    defer("The modeled performance-monitor operation has no reviewed resource identity and response projection.") => [
        GetMonitorScopeSuggestions, GetPerformanceMonitor, GetQueryResultsPerformanceMonitor,
        GetQueryStatusPerformanceMonitor,
    ],
}
