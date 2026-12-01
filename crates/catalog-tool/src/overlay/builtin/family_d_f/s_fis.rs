use super::support::{
    arn_paged, bound, correlated, inventory, queried, reviewed_with_model_deferrals, tagged, token,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fis",
        vec![
            queried(
                tagged(
                    arn_paged(
                        "ListExperimentTemplates",
                        "experimentTemplates",
                        "arn",
                        "nextToken",
                    )?,
                    "tags",
                )?,
                &["arn", "id"],
            )?,
            queried(
                tagged(
                    arn_paged("ListExperiments", "experiments", "arn", "nextToken")?,
                    "tags",
                )?,
                &["arn", "id", "experimentTemplateId"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListTargetAccountConfigurations",
                        "targetAccountConfigurations",
                        correlated(&["experimentTemplateId"], &["accountId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("experimentTemplateId", "ListExperimentTemplates", "id")],
                )?,
                &["accountId", "roleArn"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListExperimentTargetAccountConfigurations",
                        "targetAccountConfigurations",
                        correlated(&["experimentId"], &["accountId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("experimentId", "ListExperiments", "id")],
                )?,
                &["accountId", "roleArn"],
            )?,
        ],
        &[super::s_fis_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateExperimentTemplate",
    "CreateTargetAccountConfiguration",
    "DeleteExperimentTemplate",
    "DeleteTargetAccountConfiguration",
    "GetAction",
    "GetExperiment",
    "GetExperimentTargetAccountConfiguration",
    "GetExperimentTemplate",
    "GetSafetyLever",
    "GetTargetAccountConfiguration",
    "GetTargetResourceType",
    "ListExperimentResolvedTargets",
    "ListTagsForResource",
    "StartExperiment",
    "StopExperiment",
    "TagResource",
    "UntagResource",
    "UpdateExperimentTemplate",
    "UpdateSafetyLeverState",
    "UpdateTargetAccountConfiguration",
];
