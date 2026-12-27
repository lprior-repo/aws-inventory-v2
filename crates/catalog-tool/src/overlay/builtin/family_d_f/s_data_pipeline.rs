use super::support::{entries, kkey, listed, reviewed_with_model_deferrals, trunc};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "data-pipeline",
        entries(&[listed(
            "ListPipelines",
            "pipelineIdList",
            kkey(&["id"]),
            trunc("marker", "marker", "hasMoreResults"),
            &["id", "name"],
        )])?,
        &[],
        &[
            ("GetPipelineDefinition", DenyReason::Content),
            ("EvaluateExpression", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ActivatePipeline",
    "AddTags",
    "CreatePipeline",
    "DeactivatePipeline",
    "DeletePipeline",
    "DescribeObjects",
    "DescribePipelines",
    "PollForTask",
    "PutPipelineDefinition",
    "QueryObjects",
    "RemoveTags",
    "ReportTaskProgress",
    "ReportTaskRunnerHeartbeat",
    "SetStatus",
    "SetTaskStatus",
    "ValidatePipelineDefinition",
];
