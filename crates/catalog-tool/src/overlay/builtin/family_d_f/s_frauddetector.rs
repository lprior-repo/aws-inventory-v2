use super::support::{corr, inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "frauddetector",
        inventory_rows! {
            "GetDetectors" => listed("detectors", karn("arn"), tok("nextToken"),
                &["arn", "detectorId", "eventTypeName"]),
            "GetEntityTypes" => listed("entityTypes", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "GetEventTypes" => listed("eventTypes", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "GetLabels" => listed("labels", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "GetModels" => listed("models", karn("arn"), tok("nextToken"),
                &["arn", "modelId", "modelType", "eventTypeName"]),
            "GetOutcomes" => listed("outcomes", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "GetListsMetadata" => listed("lists", karn("arn"), tok("nextToken"),
                &["arn", "name", "variableType"]),
            "GetBatchImportJobs" => listed("batchImports", karn("arn"), tok("nextToken"),
                &["arn", "jobId", "status", "iamRoleArn"]),
            "GetBatchPredictionJobs" => listed("batchPredictions", karn("arn"), tok("nextToken"),
                &["arn", "jobId", "status", "iamRoleArn"]),
            "DescribeDetector" => bound("detectorVersionSummaries",
                corr(&["detectorId"], &["detectorVersionId"]), tok("nextToken"),
                &[("detectorId", "GetDetectors", "detectorId")], &["detectorVersionId", "status"]),
        }?,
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
super::super::lowering::model_deferrals! { pub(super),
    BatchCreateVariable, BatchGetVariable, CancelBatchImportJob, CancelBatchPredictionJob,
    CreateBatchImportJob, CreateBatchPredictionJob, CreateDetectorVersion, CreateList, CreateModel,
    CreateModelVersion, CreateRule, CreateVariable, DeleteBatchImportJob, DeleteBatchPredictionJob,
    DeleteDetector, DeleteDetectorVersion, DeleteEntityType, DeleteEvent, DeleteEventType,
    DeleteEventsByEventType, DeleteExternalModel, DeleteLabel, DeleteList, DeleteModel,
    DeleteModelVersion, DeleteOutcome, DeleteRule, DeleteVariable, GetDeleteEventsByEventTypeStatus,
    GetDetectorVersion, GetModelVersion, ListTagsForResource, PutDetector, PutEntityType,
    PutEventType, PutExternalModel, PutKMSEncryptionKey, PutLabel, PutOutcome, SendEvent,
    TagResource, UntagResource, UpdateDetectorVersion, UpdateDetectorVersionMetadata,
    UpdateDetectorVersionStatus, UpdateEventLabel, UpdateList, UpdateModel, UpdateModelVersion,
    UpdateModelVersionStatus, UpdateRuleMetadata, UpdateRuleVersion, UpdateVariable,
}
