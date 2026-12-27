use super::support::{arn, corr, inventory_rows, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "frauddetector",
        inventory_rows! {
            "GetDetectors" => listed("detectors", arn(), next(),
                &["arn", "detectorId", "eventTypeName"]),
            "GetEntityTypes" => listed("entityTypes", arn(), next(), &["arn", "name"]),
            "GetEventTypes" => listed("eventTypes", arn(), next(), &["arn", "name"]),
            "GetLabels" => listed("labels", arn(), next(), &["arn", "name"]),
            "GetModels" => listed("models", arn(), next(),
                &["arn", "modelId", "modelType", "eventTypeName"]),
            "GetOutcomes" => listed("outcomes", arn(), next(), &["arn", "name"]),
            "GetListsMetadata" => listed("lists", arn(), next(),
                &["arn", "name", "variableType"]),
            "GetBatchImportJobs" => listed("batchImports", arn(), next(),
                &["arn", "jobId", "status", "iamRoleArn"]),
            "GetBatchPredictionJobs" => listed("batchPredictions", arn(), next(),
                &["arn", "jobId", "status", "iamRoleArn"]),
            "DescribeDetector" => bound("detectorVersionSummaries",
                corr(&["detectorId"], &["detectorVersionId"]), next(),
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
