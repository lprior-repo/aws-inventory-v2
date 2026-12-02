use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "codepipeline",
            [
                super::codepipeline_0::part_0()?,
                super::codepipeline_0::part_1()?,
            ],
            super::codepipeline_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "codestar-connections",
            [
                super::codeconnections_0::part_0()?,
                super::codeconnections_0::part_1()?,
            ],
            super::codeconnections_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codestar-notifications",
            [super::codestar_notifications_0::part_0()?],
        )?,
        reviewed_service("cognito-identity", [super::cognito_identity_0::part_0()?])?,
        super::support::model_deferred_service(
            "cognito-identity-provider",
            [
                super::cognito_identity_provider_0::part_0()?,
                super::cognito_identity_provider_0::part_1()?,
                super::cognito_identity_provider_0::part_2()?,
                super::cognito_identity_provider_0::part_3()?,
            ],
            super::cognito_identity_provider_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("cognito-sync", [super::cognito_sync_0::part_0()?])?,
        reviewed_service(
            "comprehend",
            [
                super::comprehend_0::part_0()?,
                super::comprehend_0::part_1()?,
                super::comprehend_0::part_2()?,
                super::comprehend_0::part_3()?,
            ],
        )?,
        super::support::model_deferred_service(
            "comprehendmedical",
            [
                super::comprehendmedical_0::part_0()?,
                super::comprehendmedical_0::part_1()?,
            ],
            super::comprehendmedical_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("compute-optimizer", [super::compute_optimizer_0::part_0()?])?,
        super::support::model_deferred_service(
            "compute-optimizer-automation",
            [super::compute_optimizer_automation_0::part_0()?],
            super::compute_optimizer_automation_0::MODEL_DEFERRALS,
        )?,
    ])
}
