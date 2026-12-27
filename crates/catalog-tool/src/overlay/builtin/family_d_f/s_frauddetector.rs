use super::support::{corr, entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "frauddetector",
        entries(&[
            op("GetDetectors", "detectors", karn("arn"), tok("nextToken")).query(&[
                "arn",
                "detectorId",
                "eventTypeName",
            ]),
            op(
                "GetEntityTypes",
                "entityTypes",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "name"]),
            op("GetEventTypes", "eventTypes", karn("arn"), tok("nextToken"))
                .query(&["arn", "name"]),
            op("GetLabels", "labels", karn("arn"), tok("nextToken")).query(&["arn", "name"]),
            op("GetModels", "models", karn("arn"), tok("nextToken")).query(&[
                "arn",
                "modelId",
                "modelType",
                "eventTypeName",
            ]),
            op("GetOutcomes", "outcomes", karn("arn"), tok("nextToken")).query(&["arn", "name"]),
            op("GetListsMetadata", "lists", karn("arn"), tok("nextToken")).query(&[
                "arn",
                "name",
                "variableType",
            ]),
            op(
                "GetBatchImportJobs",
                "batchImports",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "jobId", "status", "iamRoleArn"]),
            op(
                "GetBatchPredictionJobs",
                "batchPredictions",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "jobId", "status", "iamRoleArn"]),
            op(
                "DescribeDetector",
                "detectorVersionSummaries",
                corr(&["detectorId"], &["detectorVersionId"]),
                tok("nextToken"),
            )
            .bind(&[("detectorId", "GetDetectors", "detectorId")])
            .query(&["detectorVersionId", "status"]),
        ])?,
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
