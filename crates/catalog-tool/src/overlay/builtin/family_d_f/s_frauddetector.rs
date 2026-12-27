use super::support::{Review, arn, corr, inventory_rows, next};

service_policy! {
    "frauddetector", inventory_rows! {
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
    }?;
    defer {
        DescribeModelVersions => Review::Summary("Gets all of the model versions for the specified model type or for the specified model type and model ID."),
        GetKMSEncryptionKey => Review::Summary("Gets the encryption key if a KMS key has been specified to be used to encrypt content in Amazon Fraud Detector."),
        GetVariables => Review::Custom("Variable.defaultValue may contain customer content; variable configuration is not an authorization to read stored default data.", "Gets all of the variables or the specific variable."),
    }
    deny {
        GetEventPrediction => Paid,
        GetEvent => Content,
        GetEventPredictionMetadata => Content,
        ListEventPredictions => Content,
        GetListElements => Content,
        GetExternalModels => Content,
        GetRules => Content,
    }
    model: MODEL_DEFERRALS;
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
