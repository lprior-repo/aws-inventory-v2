use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AddTags,
            CreateBatchPrediction,
            CreateDataSourceFromRDS,
            CreateDataSourceFromRedshift,
            CreateDataSourceFromS3,
            CreateEvaluation,
            CreateMLModel,
            CreateRealtimeEndpoint,
            DeleteBatchPrediction,
            DeleteDataSource,
            DeleteEvaluation,
            DeleteMLModel,
            DeleteRealtimeEndpoint,
            DeleteTags,
            UpdateBatchPrediction,
            UpdateDataSource,
            UpdateEvaluation,
            UpdateMLModel
        ],
        DenyReason::Mutating,
    ),
    Group::summary(ops![DescribeDataSources]),
    Group::context(ops![DescribeTags], "ResourceId, ResourceType"),
    Group::context(ops![GetBatchPrediction], "BatchPredictionId"),
    Group::context(ops![GetDataSource], "DataSourceId"),
    Group::context(ops![GetEvaluation], "EvaluationId"),
    Group::context(ops![GetMLModel], "MLModelId"),
    Group::deny(ops![Predict], DenyReason::Paid),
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

define_overlay!("machine-learning", GROUPS, RESOURCES);
