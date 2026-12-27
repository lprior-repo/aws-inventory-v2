use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    context("applicationComponentId") => [
        GetApplicationComponentDetails, GetApplicationComponentStrategies,
    ],
    context("id") => [GetAssessment, GetImportFileTask, GetRecommendationReportDetails],
    defer("Settings and reference data, not a resource collection. Pinned operations: Gets settings, references, or state.") => [
        GetLatestAssessmentId, GetPortfolioPreferences, GetPortfolioSummary,
    ],
    context("serverId") => [GetServerDetails, GetServerStrategies],
    deny(DenyReason::Mutating) => [
        PutPortfolioPreferences, StartAssessment, StartImportFileTask,
        StartRecommendationReportGeneration, StopAssessment, UpdateApplicationComponentConfig,
        UpdateServerConfig,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(HomeRegion "ListCollectors", "Collectors", Id::Key(&["collectorId"]), LowerNext,
        &["collectorId", "hostName"]),
    inventory!(HomeRegion "ListAnalyzableServers", "analyzableServers", Id::Key(&["hostname"]), LowerNext,
        &["hostname", "ipAddress"]),
    inventory!(HomeRegion "ListServers", "serverInfos", Id::Key(&["id"]), LowerNext,
        &["id", "name"]),
    inventory!(HomeRegion "ListApplicationComponents", "applicationComponentInfos", Id::Key(&["id"]), LowerNext,
        &["id", "name"]),
    inventory!(HomeRegion "ListImportFileTask", "taskInfos", Id::Key(&["id"]), LowerNext,
        &["id", "status"]),
];

define_overlay!("migrationhubstrategy", GROUPS, RESOURCES);
