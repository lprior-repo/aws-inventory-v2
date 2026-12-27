use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateDataset, CreateInferenceScheduler, CreateLabel, CreateLabelGroup, CreateModel,
        CreateRetrainingScheduler, DeleteDataset, DeleteInferenceScheduler, DeleteLabel,
        DeleteLabelGroup, DeleteModel, DeleteResourcePolicy, DeleteRetrainingScheduler,
        ImportDataset, ImportModelVersion, PutResourcePolicy, StartDataIngestionJob,
        StartInferenceScheduler, StartRetrainingScheduler, StopInferenceScheduler,
        StopRetrainingScheduler, TagResource, UntagResource, UpdateActiveModelVersion,
        UpdateInferenceScheduler, UpdateLabelGroup, UpdateModel, UpdateRetrainingScheduler,
    ],
    context("JobId") => [DescribeDataIngestionJob],
    context("DatasetName") => [DescribeDataset, ListSensorStatistics],
    context("InferenceSchedulerName") => [DescribeInferenceScheduler, ListInferenceExecutions],
    deny(DenyReason::Content) => [DescribeLabel, ListLabels],
    context("LabelGroupName") => [DescribeLabelGroup],
    context("ModelName") => [DescribeModel, DescribeRetrainingScheduler, ListModelVersions],
    context("ModelName, ModelVersion") => [DescribeModelVersion],
    context("ResourceArn") => [DescribeResourcePolicy, ListTagsForResource],
    summary => [ListDataIngestionJobs],
    context("InferenceSchedulerName, IntervalStartTime, IntervalEndTime") => [ListInferenceEvents],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListDatasets", "DatasetSummaries", Id::Arn("DatasetArn"), Next,
        &["DatasetArn", "DatasetName", "Status"]),
    inventory!(Region "ListInferenceSchedulers", "InferenceSchedulerSummaries", Id::Arn("InferenceSchedulerArn"), Next,
        &["InferenceSchedulerArn", "ModelName", "ModelArn", "InferenceSchedulerName", "Status"]),
    inventory!(Region "ListModels", "ModelSummaries", Id::Arn("ModelArn"), Next,
    &[
        "ModelArn", "ModelName", "DatasetName", "DatasetArn", "Status", "ActiveModelVersionArn",
        "LatestScheduledRetrainingStatus", "RetrainingSchedulerStatus",
    ]),
    inventory!(Region "ListLabelGroups", "LabelGroupSummaries", Id::Arn("LabelGroupArn"), Next,
        &["LabelGroupArn", "LabelGroupName"]),
    inventory!(Region "ListRetrainingSchedulers", "RetrainingSchedulerSummaries", Id::Arn("ModelArn"), Next,
        &["ModelArn", "ModelName", "Status"]),
];

define_overlay!("lookoutequipment", GROUPS, RESOURCES);
