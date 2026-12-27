use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateDataset,
            CreateInferenceScheduler,
            CreateLabel,
            CreateLabelGroup,
            CreateModel,
            CreateRetrainingScheduler,
            DeleteDataset,
            DeleteInferenceScheduler,
            DeleteLabel,
            DeleteLabelGroup,
            DeleteModel,
            DeleteResourcePolicy,
            DeleteRetrainingScheduler,
            ImportDataset,
            ImportModelVersion,
            PutResourcePolicy,
            StartDataIngestionJob,
            StartInferenceScheduler,
            StartRetrainingScheduler,
            StopInferenceScheduler,
            StopRetrainingScheduler,
            TagResource,
            UntagResource,
            UpdateActiveModelVersion,
            UpdateInferenceScheduler,
            UpdateLabelGroup,
            UpdateModel,
            UpdateRetrainingScheduler
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![DescribeDataIngestionJob], "JobId"),
    Group::context(ops![DescribeDataset, ListSensorStatistics], "DatasetName"),
    Group::context(
        ops![DescribeInferenceScheduler, ListInferenceExecutions],
        "InferenceSchedulerName",
    ),
    Group::deny(ops![DescribeLabel, ListLabels], DenyReason::Content),
    Group::context(ops![DescribeLabelGroup], "LabelGroupName"),
    Group::context(
        ops![
            DescribeModel,
            DescribeRetrainingScheduler,
            ListModelVersions
        ],
        "ModelName",
    ),
    Group::context(ops![DescribeModelVersion], "ModelName, ModelVersion"),
    Group::context(
        ops![DescribeResourcePolicy, ListTagsForResource],
        "ResourceArn",
    ),
    Group::summary(ops![ListDataIngestionJobs]),
    Group::context(
        ops![ListInferenceEvents],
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

define_overlay!("lookoutequipment", GROUPS, RESOURCES);
