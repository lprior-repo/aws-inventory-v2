use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "machine-learning", &[
    inventory!(Region "DescribeMLModels", "Results", Id::Key(&["MLModelId"]), Next,
        &["MLModelId", "TrainingDataSourceId", "Name", "Status", "MLModelType"]),
    inventory!(Region "DescribeEvaluations", "Results", Id::Key(&["EvaluationId"]), Next,
        &["EvaluationId", "MLModelId", "EvaluationDataSourceId", "Name", "Status"]),
    inventory!(Region "DescribeBatchPredictions", "Results", Id::Key(&["BatchPredictionId"]), Next,
        &["BatchPredictionId", "MLModelId", "BatchPredictionDataSourceId", "Name", "Status"]),
];
    deny(DenyReason::Mutating) => [
        AddTags, CreateBatchPrediction, CreateDataSourceFromRDS, CreateDataSourceFromRedshift,
        CreateDataSourceFromS3, CreateEvaluation, CreateMLModel, CreateRealtimeEndpoint,
        DeleteBatchPrediction, DeleteDataSource, DeleteEvaluation, DeleteMLModel,
        DeleteRealtimeEndpoint, DeleteTags, UpdateBatchPrediction, UpdateDataSource,
        UpdateEvaluation, UpdateMLModel,
    ],
    summary => [DescribeDataSources],
    context("ResourceId, ResourceType") => [DescribeTags],
    context("BatchPredictionId") => [GetBatchPrediction],
    context("DataSourceId") => [GetDataSource],
    context("EvaluationId") => [GetEvaluation],
    context("MLModelId") => [GetMLModel],
    deny(DenyReason::Paid) => [Predict],
}
