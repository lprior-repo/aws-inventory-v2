use super::support::{arn, corr, inventory_rows, next, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fis",
        inventory_rows! {
            "ListExperimentTemplates" => listed("experimentTemplates", arn(), next(),
                &["arn", "id"]).tags("tags"),
            "ListExperiments" => listed("experiments", arn(), next(),
                &["arn", "id", "experimentTemplateId"]).tags("tags"),
            "ListTargetAccountConfigurations" => bound("targetAccountConfigurations",
                corr(&["experimentTemplateId"], &["accountId"]), next(),
                &[("experimentTemplateId", "ListExperimentTemplates", "id")], &["accountId", "roleArn"]),
            "ListExperimentTargetAccountConfigurations" => bound("targetAccountConfigurations",
                corr(&["experimentId"], &["accountId"]), next(),
                &[("experimentId", "ListExperiments", "id")], &["accountId", "roleArn"]),
        }?,
        &[super::s_fis_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    CreateExperimentTemplate, CreateTargetAccountConfiguration, DeleteExperimentTemplate,
    DeleteTargetAccountConfiguration, GetAction, GetExperiment,
    GetExperimentTargetAccountConfiguration, GetExperimentTemplate, GetSafetyLever,
    GetTargetAccountConfiguration, GetTargetResourceType, ListExperimentResolvedTargets,
    ListTagsForResource, StartExperiment, StopExperiment, TagResource, UntagResource,
    UpdateExperimentTemplate, UpdateSafetyLeverState, UpdateTargetAccountConfiguration,
}
