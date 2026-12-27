use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreatePerformanceAnalysisReport",
            "DeletePerformanceAnalysisReport",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        &[
            "DescribeDimensionKeys",
            "GetDimensionKeyDetails",
            "GetPerformanceAnalysisReport",
            "GetResourceMetrics",
        ],
        DenyReason::Content,
    ),
    Group::defer(
        &[
            "GetResourceMetadata",
            "ListAvailableResourceDimensions",
            "ListAvailableResourceMetrics",
            "ListPerformanceAnalysisReportRecommendations",
            "ListPerformanceAnalysisReports",
            "ListTagsForResource",
        ],
        "Performance Insights reads SQL/dimension values and metrics for an externally supplied database identifier; it is not infrastructure discovery.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pi", GROUPS, &[])
}
