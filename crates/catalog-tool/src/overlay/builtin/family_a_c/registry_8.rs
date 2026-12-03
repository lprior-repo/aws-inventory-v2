use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "cloudwatchomni",
            [
                super::cloudwatchomni_0::part_0()?,
                super::cloudwatchomni_0::part_1()?,
                super::cloudwatchomni_0::part_2()?,
            ],
            super::cloudwatchomni_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "codeartifact",
            [
                super::codeartifact_0::part_0()?,
                super::codeartifact_0::part_1()?,
            ],
            super::codeartifact_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "codebuild",
            [
                super::codebuild_0::part_0()?,
                super::codebuild_0::part_1()?,
                super::codebuild_0::part_2()?,
            ],
            super::codebuild_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("codecatalyst", [super::codecatalyst_0::part_0()?])?,
        super::support::model_deferred_service(
            "codecommit",
            [
                super::codecommit_0::part_0()?,
                super::codecommit_0::part_1()?,
                super::codecommit_0::part_2()?,
            ],
            super::codecommit_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "codeconnections",
            [
                super::codeconnections_0::part_0()?,
                super::codeconnections_0::part_1()?,
            ],
            super::codeconnections_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "codedeploy",
            [
                super::codedeploy_0::part_0()?,
                super::codedeploy_0::part_1()?,
            ],
            super::codedeploy_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("codeguru-reviewer", [super::codeguru_reviewer_0::part_0()?])?,
        reviewed_service("codeguru-security", [super::codeguru_security_0::part_0()?])?,
        super::support::model_deferred_service(
            "codeguruprofiler",
            [super::codeguruprofiler_0::part_0()?],
            super::codeguruprofiler_0::MODEL_DEFERRALS,
        )?,
    ])
}
