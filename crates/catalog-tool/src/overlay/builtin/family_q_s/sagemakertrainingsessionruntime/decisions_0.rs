use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetSamplingOperationResult",
            "Required selectors trainingSessionName, operationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members status, operationResult, errorDetails. Pinned purpose: Retrieves the current status and result of a previously submitted sampling operation. Poll this operation until the status reaches a terminal state (Completed or Failed).",
        ),
        (
            "GetTrainingOperationResult",
            "Required selectors trainingSessionName, operationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members status, operationResult, errorDetails, tokenUsage. Pinned purpose: Retrieves the current status and result of a previously submitted training operation. Poll this operation until the status reaches a terminal state (Completed, Failed, or Skipped).",
        ),
        (
            "SampleTrainingSessionWithResponseStream",
            "Required selectors trainingSessionName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members contentType, body. Pinned purpose: Streams inference responses from the model associated with the specified training session. Use this operation for real-time token-by-token generation. The service passes the request body to the model without modification.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "ExecuteSamplingOperation",
            "ExecuteTrainingOperation",
            "SampleTrainingSession",
        ],
    )],
};
