use crate::classes::DenyReason;

define_overlay! { "pi";
    deny(DenyReason::Mutating) => [
        CreatePerformanceAnalysisReport, DeletePerformanceAnalysisReport, TagResource,
        UntagResource,
    ],
    deny(DenyReason::Content) => [
        DescribeDimensionKeys, GetDimensionKeyDetails, GetPerformanceAnalysisReport,
        GetResourceMetrics,
    ],
    defer("Performance Insights reads SQL/dimension values and metrics for an externally supplied database identifier; it is not infrastructure discovery.") => [
        GetResourceMetadata, ListAvailableResourceDimensions, ListAvailableResourceMetrics,
        ListPerformanceAnalysisReportRecommendations, ListPerformanceAnalysisReports,
        ListTagsForResource,
    ],
}
