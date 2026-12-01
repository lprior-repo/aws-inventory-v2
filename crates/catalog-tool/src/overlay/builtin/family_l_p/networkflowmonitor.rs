use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["GetMonitor"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (monitorName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
            "GetQueryResultsMonitorTopContributors",
            "GetQueryStatusMonitorTopContributors",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (monitorName, queryId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
            "GetQueryResultsWorkloadInsightsTopContributors",
            "GetQueryResultsWorkloadInsightsTopContributorsData",
            "GetQueryStatusWorkloadInsightsTopContributors",
            "GetQueryStatusWorkloadInsightsTopContributorsData",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (scopeId, queryId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetScope"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (scopeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
            "GetMonitorScopeSuggestions",
            "GetPerformanceMonitor",
            "GetQueryResultsPerformanceMonitor",
            "GetQueryStatusPerformanceMonitor",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "The modeled performance-monitor operation has no reviewed resource identity and response projection.",
        ),
    },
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
