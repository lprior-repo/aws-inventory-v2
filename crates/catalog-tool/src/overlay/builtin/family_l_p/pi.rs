use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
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
};

define_overlay!("pi", GROUPS, &[]);
