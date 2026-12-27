use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateDataset",
            "CreateInferenceScheduler",
            "CreateLabel",
            "CreateLabelGroup",
            "CreateModel",
            "CreateRetrainingScheduler",
            "DeleteDataset",
            "DeleteInferenceScheduler",
            "DeleteLabel",
            "DeleteLabelGroup",
            "DeleteModel",
            "DeleteResourcePolicy",
            "DeleteRetrainingScheduler",
            "ImportDataset",
            "ImportModelVersion",
            "PutResourcePolicy",
            "StartDataIngestionJob",
            "StartInferenceScheduler",
            "StartRetrainingScheduler",
            "StopInferenceScheduler",
            "StopRetrainingScheduler",
            "TagResource",
            "UntagResource",
            "UpdateActiveModelVersion",
            "UpdateInferenceScheduler",
            "UpdateLabelGroup",
            "UpdateModel",
            "UpdateRetrainingScheduler",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["DescribeDataIngestionJob"], "JobId"),
    Group::context(&["DescribeDataset", "ListSensorStatistics"], "DatasetName"),
    Group::context(
        &["DescribeInferenceScheduler", "ListInferenceExecutions"],
        "InferenceSchedulerName",
    ),
    Group::deny(&["DescribeLabel", "ListLabels"], DenyReason::Content),
    Group::context(&["DescribeLabelGroup"], "LabelGroupName"),
    Group::context(
        &[
            "DescribeModel",
            "DescribeRetrainingScheduler",
            "ListModelVersions",
        ],
        "ModelName",
    ),
    Group::context(&["DescribeModelVersion"], "ModelName, ModelVersion"),
    Group::context(
        &["DescribeResourcePolicy", "ListTagsForResource"],
        "ResourceArn",
    ),
    Group::summary(&["ListDataIngestionJobs"]),
    Group::context(
        &["ListInferenceEvents"],
        "InferenceSchedulerName, IntervalStartTime, IntervalEndTime",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListDatasets",
        "DatasetSummaries",
        Id::Arn("DatasetArn"),
        Some(("NextToken", "NextToken")),
        &["DatasetArn", "DatasetName", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListInferenceSchedulers",
        "InferenceSchedulerSummaries",
        Id::Arn("InferenceSchedulerArn"),
        Some(("NextToken", "NextToken")),
        &[
            "InferenceSchedulerArn",
            "ModelName",
            "ModelArn",
            "InferenceSchedulerName",
            "Status",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListModels",
        "ModelSummaries",
        Id::Arn("ModelArn"),
        Some(("NextToken", "NextToken")),
        &[
            "ModelArn",
            "ModelName",
            "DatasetName",
            "DatasetArn",
            "Status",
            "ActiveModelVersionArn",
            "LatestScheduledRetrainingStatus",
            "RetrainingSchedulerStatus",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListLabelGroups",
        "LabelGroupSummaries",
        Id::Arn("LabelGroupArn"),
        Some(("NextToken", "NextToken")),
        &["LabelGroupArn", "LabelGroupName"],
        None,
    ),
    Resource::regional_inventory(
        "ListRetrainingSchedulers",
        "RetrainingSchedulerSummaries",
        Id::Arn("ModelArn"),
        Some(("NextToken", "NextToken")),
        &["ModelArn", "ModelName", "Status"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lookoutequipment", GROUPS, RESOURCES)
}
