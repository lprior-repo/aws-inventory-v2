use super::support::{corr, inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fis",
        inventory_rows! {
            "ListExperimentTemplates" => listed("experimentTemplates", karn("arn"), tok("nextToken"),
                &["arn", "id"]).tags("tags"),
            "ListExperiments" => listed("experiments", karn("arn"), tok("nextToken"),
                &["arn", "id", "experimentTemplateId"]).tags("tags"),
            "ListTargetAccountConfigurations" => bound("targetAccountConfigurations",
                corr(&["experimentTemplateId"], &["accountId"]), tok("nextToken"),
                &[("experimentTemplateId", "ListExperimentTemplates", "id")], &["accountId", "roleArn"]),
            "ListExperimentTargetAccountConfigurations" => bound("targetAccountConfigurations",
                corr(&["experimentId"], &["accountId"]), tok("nextToken"),
                &[("experimentId", "ListExperiments", "id")], &["accountId", "roleArn"]),
        }?,
        &[super::s_fis_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    CreateExperimentTemplate, CreateTargetAccountConfiguration, DeleteExperimentTemplate,
    DeleteTargetAccountConfiguration, GetAction, GetExperiment,
    GetExperimentTargetAccountConfiguration, GetExperimentTemplate, GetSafetyLever,
    GetTargetAccountConfiguration, GetTargetResourceType, ListExperimentResolvedTargets,
    ListTagsForResource, StartExperiment, StopExperiment, TagResource, UntagResource,
    UpdateExperimentTemplate, UpdateSafetyLeverState, UpdateTargetAccountConfiguration,
}
