use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    codeconnections_0, codepipeline_0, codestar_notifications_0, cognito_identity_0,
    cognito_identity_provider_0, cognito_sync_0, comprehend_0, comprehendmedical_0,
    compute_optimizer_0, compute_optimizer_automation_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "codepipeline",
            &[codepipeline_0::part_0, codepipeline_0::part_1],
            &[codepipeline_0::REVIEWS],
            codepipeline_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codestar-connections",
            &[codeconnections_0::part_0],
            &[],
            codeconnections_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codestar-notifications",
            &[codestar_notifications_0::part_0],
            &[codestar_notifications_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cognito-identity",
            &[cognito_identity_0::part_0],
            &[cognito_identity_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cognito-identity-provider",
            &[
                cognito_identity_provider_0::part_1,
                cognito_identity_provider_0::part_2,
            ],
            &[cognito_identity_provider_0::REVIEWS],
            cognito_identity_provider_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cognito-sync",
            &[cognito_sync_0::part_0],
            &[cognito_sync_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "comprehend",
            &[comprehend_0::part_1, comprehend_0::part_2],
            &[comprehend_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "comprehendmedical",
            &[comprehendmedical_0::part_0],
            &[],
            comprehendmedical_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "compute-optimizer",
            &[compute_optimizer_0::part_0],
            &[],
            &[],
        )?,
        reviewed_service(
            "compute-optimizer-automation",
            &[compute_optimizer_automation_0::part_0],
            &[compute_optimizer_automation_0::REVIEWS],
            compute_optimizer_automation_0::MODEL_DEFERRALS,
        )?,
    ])
}
