use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "AddTags",
            "CreateBatchPrediction",
            "CreateDataSourceFromRDS",
            "CreateDataSourceFromRedshift",
            "CreateDataSourceFromS3",
            "CreateEvaluation",
            "CreateMLModel",
            "CreateRealtimeEndpoint",
            "DeleteBatchPrediction",
            "DeleteDataSource",
            "DeleteEvaluation",
            "DeleteMLModel",
            "DeleteRealtimeEndpoint",
            "DeleteTags",
            "UpdateBatchPrediction",
            "UpdateDataSource",
            "UpdateEvaluation",
            "UpdateMLModel",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["DescribeDataSources"],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["DescribeTags"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceId, ResourceType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetBatchPrediction"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (BatchPredictionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetDataSource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (DataSourceId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetEvaluation"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (EvaluationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetMLModel"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (MLModelId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["Predict"],
        class: OverlayClass::Deny(DenyReason::Paid),
        reason: None,
    },
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "DescribeMLModels",
        "Results",
        Id::Key(&["MLModelId"]),
        Some(("NextToken", "NextToken")),
        &[
            "MLModelId",
            "TrainingDataSourceId",
            "Name",
            "Status",
            "MLModelType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeEvaluations",
        "Results",
        Id::Key(&["EvaluationId"]),
        Some(("NextToken", "NextToken")),
        &[
            "EvaluationId",
            "MLModelId",
            "EvaluationDataSourceId",
            "Name",
            "Status",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeBatchPredictions",
        "Results",
        Id::Key(&["BatchPredictionId"]),
        Some(("NextToken", "NextToken")),
        &[
            "BatchPredictionId",
            "MLModelId",
            "BatchPredictionDataSourceId",
            "Name",
            "Status",
        ],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("machine-learning", GROUPS, RESOURCES)
}
