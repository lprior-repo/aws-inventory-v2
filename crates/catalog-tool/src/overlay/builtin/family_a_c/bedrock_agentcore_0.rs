use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListABTests",
        deferred(
            "No safe resource collection plan is approved for this modeled operation. Its output is abTests; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all A/B tests in the account.",
        ),
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListBatchEvaluations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is batchEvaluations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all batch evaluations in the account, providing summary information about each evaluation's status and configuration.",
            ),
        ),
        ("ListEvents", denied(DenyReason::Content)),
        ("ListMemoryRecords", denied(DenyReason::Content)),
        (
            "ListRecommendations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is recommendationSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all recommendations in the account, with optional filtering by status.",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCreateMemoryRecords",
    "BatchDeleteMemoryRecords",
    "BatchUpdateMemoryRecords",
    "CompleteResourceTokenAuth",
    "CreateABTest",
    "CreateEvent",
    "CreatePaymentInstrument",
    "CreatePaymentSession",
    "DeleteABTest",
    "DeleteBatchEvaluation",
    "DeleteCapacityProviderSession",
    "DeleteEvent",
    "DeleteMemoryRecord",
    "DeletePaymentInstrument",
    "DeletePaymentSession",
    "DeleteRecommendation",
    "Evaluate",
    "GetABTest",
    "GetAgentCard",
    "GetBatchEvaluation",
    "GetBrowserSession",
    "GetCodeInterpreterSession",
    "GetEvent",
    "GetMemoryRecord",
    "GetPaymentInstrument",
    "GetPaymentInstrumentBalance",
    "GetPaymentSession",
    "GetRecommendation",
    "GetResourceApiKey",
    "GetResourceOauth2Token",
    "GetResourcePaymentToken",
    "GetWorkloadAccessToken",
    "GetWorkloadAccessTokenForJWT",
    "GetWorkloadAccessTokenForUserId",
    "IngestData",
    "InvokeAgentRuntime",
    "InvokeAgentRuntimeCommand",
    "InvokeBrowser",
    "InvokeCodeInterpreter",
    "InvokeHarness",
    "InvokeWebSearch",
    "ListActors",
    "ListBrowserSessions",
    "ListCodeInterpreterSessions",
    "ListMemoryExtractionJobs",
    "ListPaymentInstruments",
    "ListPaymentSessions",
    "ListSessions",
    "ProcessPayment",
    "RetrieveMemoryRecords",
    "SaveBrowserSessionProfile",
    "SearchRegistryRecords",
    "StartBatchEvaluation",
    "StartBrowserSession",
    "StartCodeInterpreterSession",
    "StartMemoryExtractionJob",
    "StartRecommendation",
    "StopBatchEvaluation",
    "StopBrowserSession",
    "StopCodeInterpreterSession",
    "StopRuntimeSession",
    "UpdateABTest",
    "UpdateBrowserStream",
];
