use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateMonitor,
            CreatePerformanceMonitor,
            CreateScope,
            DeleteMonitor,
            DeletePerformanceMonitor,
            DeleteScope,
            StartQueryMonitorTopContributors,
            StartQueryPerformanceMonitor,
            StartQueryWorkloadInsightsTopContributors,
            StartQueryWorkloadInsightsTopContributorsData,
            StopQueryMonitorTopContributors,
            StopQueryPerformanceMonitor,
            StopQueryWorkloadInsightsTopContributors,
            StopQueryWorkloadInsightsTopContributorsData,
            TagResource,
            UntagResource,
            UpdateMonitor,
            UpdatePerformanceMonitor,
            UpdateScope
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetMonitor], "monitorName"),
    Group::context(
        ops![
            GetQueryResultsMonitorTopContributors,
            GetQueryStatusMonitorTopContributors
        ],
        "monitorName, queryId",
    ),
    Group::context(
        ops![
            GetQueryResultsWorkloadInsightsTopContributors,
            GetQueryResultsWorkloadInsightsTopContributorsData,
            GetQueryStatusWorkloadInsightsTopContributors,
            GetQueryStatusWorkloadInsightsTopContributorsData
        ],
        "scopeId, queryId",
    ),
    Group::context(ops![GetScope], "scopeId"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
    Group::defer(
        ops![
            GetMonitorScopeSuggestions,
            GetPerformanceMonitor,
            GetQueryResultsPerformanceMonitor,
            GetQueryStatusPerformanceMonitor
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

define_overlay!("networkflowmonitor", GROUPS, RESOURCES);
