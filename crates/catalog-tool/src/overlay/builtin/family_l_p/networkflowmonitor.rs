use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateMonitor",
            "CreatePerformanceMonitor",
            "CreateScope",
            "DeleteMonitor",
            "DeletePerformanceMonitor",
            "DeleteScope",
            "StartQueryMonitorTopContributors",
            "StartQueryPerformanceMonitor",
            "StartQueryWorkloadInsightsTopContributors",
            "StartQueryWorkloadInsightsTopContributorsData",
            "StopQueryMonitorTopContributors",
            "StopQueryPerformanceMonitor",
            "StopQueryWorkloadInsightsTopContributors",
            "StopQueryWorkloadInsightsTopContributorsData",
            "TagResource",
            "UntagResource",
            "UpdateMonitor",
            "UpdatePerformanceMonitor",
            "UpdateScope",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetMonitor"], "monitorName"),
    Group::context(
        &[
            "GetQueryResultsMonitorTopContributors",
            "GetQueryStatusMonitorTopContributors",
        ],
        "monitorName, queryId",
    ),
    Group::context(
        &[
            "GetQueryResultsWorkloadInsightsTopContributors",
            "GetQueryResultsWorkloadInsightsTopContributorsData",
            "GetQueryStatusWorkloadInsightsTopContributors",
            "GetQueryStatusWorkloadInsightsTopContributorsData",
        ],
        "scopeId, queryId",
    ),
    Group::context(&["GetScope"], "scopeId"),
    Group::context(&["ListTagsForResource"], "resourceArn"),
    Group::defer(
        &[
            "GetMonitorScopeSuggestions",
            "GetPerformanceMonitor",
            "GetQueryResultsPerformanceMonitor",
            "GetQueryStatusPerformanceMonitor",
        ],
        "The modeled performance-monitor operation has no reviewed resource identity and response projection.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListMonitors",
        "monitors",
        Id::Arn("monitorArn"),
        Some(("nextToken", "nextToken")),
        &["monitorArn", "monitorName", "monitorStatus"],
        None,
    ),
    Resource::regional_inventory(
        "ListScopes",
        "scopes",
        Id::Arn("scopeArn"),
        Some(("nextToken", "nextToken")),
        &["scopeArn", "scopeId", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListPerformanceMonitors",
        "monitors",
        Id::Key(&["monitorName"]),
        Some(("nextToken", "nextToken")),
        &["monitorName"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("networkflowmonitor", GROUPS, RESOURCES)
}
