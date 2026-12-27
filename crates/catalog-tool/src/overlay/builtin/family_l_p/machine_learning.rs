use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::summary(&["DescribeDataSources"]),
    Group::context(&["DescribeTags"], "ResourceId, ResourceType"),
    Group::context(&["GetBatchPrediction"], "BatchPredictionId"),
    Group::context(&["GetDataSource"], "DataSourceId"),
    Group::context(&["GetEvaluation"], "EvaluationId"),
    Group::context(&["GetMLModel"], "MLModelId"),
    Group::deny(&["Predict"], DenyReason::Paid),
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
