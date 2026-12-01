use super::support::{inventory, key, queried, reviewed_with_model_deferrals, truncated};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "data-pipeline",
        vec![queried(
            inventory(
                "ListPipelines",
                "pipelineIdList",
                key(&["id"])?,
                truncated("marker", "marker", "hasMoreResults")?,
            )?,
            &["id", "name"],
        )?],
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
