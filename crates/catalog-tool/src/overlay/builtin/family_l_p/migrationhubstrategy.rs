use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::context(
        &[
            "GetApplicationComponentDetails",
            "GetApplicationComponentStrategies",
        ],
        "applicationComponentId",
    ),
    Group::context(
        &[
            "GetAssessment",
            "GetImportFileTask",
            "GetRecommendationReportDetails",
        ],
        "id",
    ),
    Group::defer(
        &[
            "GetLatestAssessmentId",
            "GetPortfolioPreferences",
            "GetPortfolioSummary",
        ],
        "Settings and reference data, not a resource collection. Pinned operations: Gets settings, references, or state.",
    ),
    Group::context(&["GetServerDetails", "GetServerStrategies"], "serverId"),
    Group::deny(
        &[
            "PutPortfolioPreferences",
            "StartAssessment",
            "StartImportFileTask",
            "StartRecommendationReportGeneration",
            "StopAssessment",
            "UpdateApplicationComponentConfig",
            "UpdateServerConfig",
        ],
        DenyReason::Mutating,
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::home_region_inventory(
        "ListCollectors",
        "Collectors",
        Id::Key(&["collectorId"]),
        Some(("nextToken", "nextToken")),
        &["collectorId", "hostName"],
        None,
    ),
    Resource::home_region_inventory(
        "ListAnalyzableServers",
        "analyzableServers",
        Id::Key(&["hostname"]),
        Some(("nextToken", "nextToken")),
        &["hostname", "ipAddress"],
        None,
    ),
    Resource::home_region_inventory(
        "ListServers",
        "serverInfos",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "name"],
        None,
    ),
    Resource::home_region_inventory(
        "ListApplicationComponents",
        "applicationComponentInfos",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "name"],
        None,
    ),
    Resource::home_region_inventory(
        "ListImportFileTask",
        "taskInfos",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "status"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migrationhubstrategy", GROUPS, RESOURCES)
}
