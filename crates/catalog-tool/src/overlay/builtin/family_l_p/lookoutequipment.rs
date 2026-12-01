use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["DescribeDataIngestionJob"],
        "Expansion requires request context (JobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDataset", "ListSensorStatistics"],
        "Expansion requires request context (DatasetName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInferenceScheduler", "ListInferenceExecutions"],
        "Expansion requires request context (InferenceSchedulerName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(&["DescribeLabel", "ListLabels"], DenyReason::Content),
    Group::defer(
        &["DescribeLabelGroup"],
        "Expansion requires request context (LabelGroupName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeModel",
            "DescribeRetrainingScheduler",
            "ListModelVersions",
        ],
        "Expansion requires request context (ModelName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeModelVersion"],
        "Expansion requires request context (ModelName, ModelVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeResourcePolicy", "ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListDataIngestionJobs"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListInferenceEvents"],
        "Expansion requires request context (InferenceSchedulerName, IntervalStartTime, IntervalEndTime); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListDatasets",
        items: "DatasetSummaries",
        id: Id::Arn("DatasetArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["DatasetArn", "DatasetName", "Status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListInferenceSchedulers",
        items: "InferenceSchedulerSummaries",
        id: Id::Arn("InferenceSchedulerArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &[
            "InferenceSchedulerArn",
            "ModelName",
            "ModelArn",
            "InferenceSchedulerName",
            "Status",
        ],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListModels",
        items: "ModelSummaries",
        id: Id::Arn("ModelArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &[
            "ModelArn",
            "ModelName",
            "DatasetName",
            "DatasetArn",
            "Status",
            "ActiveModelVersionArn",
            "LatestScheduledRetrainingStatus",
            "RetrainingSchedulerStatus",
        ],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListLabelGroups",
        items: "LabelGroupSummaries",
        id: Id::Arn("LabelGroupArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["LabelGroupArn", "LabelGroupName"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListRetrainingSchedulers",
        items: "RetrainingSchedulerSummaries",
        id: Id::Arn("ModelArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["ModelArn", "ModelName", "Status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lookoutequipment", GROUPS, RESOURCES)
}
