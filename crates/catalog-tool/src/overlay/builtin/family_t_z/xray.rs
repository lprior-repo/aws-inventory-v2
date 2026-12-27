use super::{Policy, reviewed, xray_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "xray",
        xray_plans_1::plans()?,
        &[
            (
                "BatchGetTraces GetInsight GetInsightEvents GetInsightImpactGraph GetInsightSummaries GetRetrievedTracesGraph GetServiceGraph GetTimeSeriesServiceStatistics GetTraceGraph GetTraceSummaries ListRetrievedTraces",
                Policy::Content,
            ),
            (
                "CancelTraceRetrieval CreateGroup CreateSamplingRule DeleteGroup DeleteResourcePolicy DeleteSamplingRule PutEncryptionConfig PutResourcePolicy PutTelemetryRecords PutTraceSegments StartTraceRetrieval TagResource UntagResource UpdateGroup UpdateIndexingRule UpdateSamplingRule UpdateTraceSegmentDestination",
                Policy::Mutating,
            ),
            (
                "GetEncryptionConfig GetSamplingStatisticSummaries GetTraceSegmentDestination",
                Policy::Aggregate,
            ),
            (
                "GetSamplingTargets",
                Policy::Missing("SamplingStatisticsDocuments"),
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
