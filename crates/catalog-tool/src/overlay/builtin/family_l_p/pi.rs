use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreatePerformanceAnalysisReport,
            DeletePerformanceAnalysisReport,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        ops![
            DescribeDimensionKeys,
            GetDimensionKeyDetails,
            GetPerformanceAnalysisReport,
            GetResourceMetrics
        ],
        DenyReason::Content,
    ),
    Group::defer(
        ops![
            GetResourceMetadata,
            ListAvailableResourceDimensions,
            ListAvailableResourceMetrics,
            ListPerformanceAnalysisReportRecommendations,
            ListPerformanceAnalysisReports,
            ListTagsForResource
        ],
        "Performance Insights reads SQL/dimension values and metrics for an externally supplied database identifier; it is not infrastructure discovery.",
    ),
];

define_overlay!("pi", GROUPS, &[]);
