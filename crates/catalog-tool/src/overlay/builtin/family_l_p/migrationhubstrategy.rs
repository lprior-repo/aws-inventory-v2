use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "migrationhubstrategy", &[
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
}
