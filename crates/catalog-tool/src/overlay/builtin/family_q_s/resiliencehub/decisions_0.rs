use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListMetrics",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members rows, nextToken. Pinned request/ownership contract: Lists the metrics that can be exported.",
        ),
        (
            "ListResourceGroupingRecommendations",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members groupingRecommendations, nextToken. Pinned request/ownership contract: Lists the resource grouping recommendations suggested by Resilience Hub for your application.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for your resources in your Resilience Hub applications.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AcceptResourceGroupingRecommendations",
                "AddDraftAppVersionResourceMappings",
                "BatchUpdateRecommendationStatus",
                "CreateApp",
                "CreateAppVersionAppComponent",
                "CreateAppVersionResource",
                "CreateRecommendationTemplate",
                "CreateResiliencyPolicy",
                "DeleteApp",
                "DeleteAppAssessment",
                "DeleteAppInputSource",
                "DeleteAppVersionAppComponent",
                "DeleteAppVersionResource",
                "DeleteRecommendationTemplate",
                "DeleteResiliencyPolicy",
                "ImportResourcesToDraftAppVersion",
                "PutDraftAppVersionTemplate",
                "RejectResourceGroupingRecommendations",
                "RemoveDraftAppVersionResourceMappings",
                "StartAppAssessment",
                "StartMetricsExport",
                "StartResourceGroupingRecommendationTask",
                "TagResource",
                "UntagResource",
                "UpdateApp",
            ],
        ),
        (
            DenyReason::ReferenceData,
            &["ListSuggestedResiliencyPolicies"],
        ),
    ],
};
