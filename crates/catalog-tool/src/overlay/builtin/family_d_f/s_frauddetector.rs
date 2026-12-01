use super::support::{
    arn_paged, bound, correlated, inventory, queried, reviewed_with_model_deferrals, token,
};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "frauddetector",
        vec![
            queried(
                arn_paged("GetDetectors", "detectors", "arn", "nextToken")?,
                &["arn", "detectorId", "eventTypeName"],
            )?,
            queried(
                arn_paged("GetEntityTypes", "entityTypes", "arn", "nextToken")?,
                &["arn", "name"],
            )?,
            queried(
                arn_paged("GetEventTypes", "eventTypes", "arn", "nextToken")?,
                &["arn", "name"],
            )?,
            queried(
                arn_paged("GetLabels", "labels", "arn", "nextToken")?,
                &["arn", "name"],
            )?,
            queried(
                arn_paged("GetModels", "models", "arn", "nextToken")?,
                &["arn", "modelId", "modelType", "eventTypeName"],
            )?,
            queried(
                arn_paged("GetOutcomes", "outcomes", "arn", "nextToken")?,
                &["arn", "name"],
            )?,
            queried(
                arn_paged("GetListsMetadata", "lists", "arn", "nextToken")?,
                &["arn", "name", "variableType"],
            )?,
            queried(
                arn_paged("GetBatchImportJobs", "batchImports", "arn", "nextToken")?,
                &["arn", "jobId", "status", "iamRoleArn"],
            )?,
            queried(
                arn_paged(
                    "GetBatchPredictionJobs",
                    "batchPredictions",
                    "arn",
                    "nextToken",
                )?,
                &["arn", "jobId", "status", "iamRoleArn"],
            )?,
            queried(
                bound(
                    inventory(
                        "DescribeDetector",
                        "detectorVersionSummaries",
                        correlated(&["detectorId"], &["detectorVersionId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("detectorId", "GetDetectors", "detectorId")],
                )?,
                &["detectorVersionId", "status"],
            )?,
        ],
        &[
            super::s_frauddetector_decisions_0::ENTRIES,
            super::s_frauddetector_decisions_1::ENTRIES,
        ],
        &[
            ("GetEventPrediction", DenyReason::Paid),
            ("GetEvent", DenyReason::Content),
            ("GetEventPredictionMetadata", DenyReason::Content),
            ("ListEventPredictions", DenyReason::Content),
            ("GetListElements", DenyReason::Content),
            ("GetExternalModels", DenyReason::Content),
            ("GetRules", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCreateVariable",
    "BatchGetVariable",
    "CancelBatchImportJob",
    "CancelBatchPredictionJob",
    "CreateBatchImportJob",
    "CreateBatchPredictionJob",
    "CreateDetectorVersion",
    "CreateList",
    "CreateModel",
    "CreateModelVersion",
    "CreateRule",
    "CreateVariable",
    "DeleteBatchImportJob",
    "DeleteBatchPredictionJob",
    "DeleteDetector",
    "DeleteDetectorVersion",
    "DeleteEntityType",
    "DeleteEvent",
    "DeleteEventType",
    "DeleteEventsByEventType",
    "DeleteExternalModel",
    "DeleteLabel",
    "DeleteList",
    "DeleteModel",
    "DeleteModelVersion",
    "DeleteOutcome",
    "DeleteRule",
    "DeleteVariable",
    "GetDeleteEventsByEventTypeStatus",
    "GetDetectorVersion",
    "GetModelVersion",
    "ListTagsForResource",
    "PutDetector",
    "PutEntityType",
    "PutEventType",
    "PutExternalModel",
    "PutKMSEncryptionKey",
    "PutLabel",
    "PutOutcome",
    "SendEvent",
    "TagResource",
    "UntagResource",
    "UpdateDetectorVersion",
    "UpdateDetectorVersionMetadata",
    "UpdateDetectorVersionStatus",
    "UpdateEventLabel",
    "UpdateList",
    "UpdateModel",
    "UpdateModelVersion",
    "UpdateModelVersionStatus",
    "UpdateRuleMetadata",
    "UpdateRuleVersion",
    "UpdateVariable",
];
