use super::support::{corr, entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fis",
        entries(&[
            op(
                "ListExperimentTemplates",
                "experimentTemplates",
                karn("arn"),
                tok("nextToken"),
            )
            .tags("tags")
            .query(&["arn", "id"]),
            op(
                "ListExperiments",
                "experiments",
                karn("arn"),
                tok("nextToken"),
            )
            .tags("tags")
            .query(&["arn", "id", "experimentTemplateId"]),
            op(
                "ListTargetAccountConfigurations",
                "targetAccountConfigurations",
                corr(&["experimentTemplateId"], &["accountId"]),
                tok("nextToken"),
            )
            .bind(&[("experimentTemplateId", "ListExperimentTemplates", "id")])
            .query(&["accountId", "roleArn"]),
            op(
                "ListExperimentTargetAccountConfigurations",
                "targetAccountConfigurations",
                corr(&["experimentId"], &["accountId"]),
                tok("nextToken"),
            )
            .bind(&[("experimentId", "ListExperiments", "id")])
            .query(&["accountId", "roleArn"]),
        ])?,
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
