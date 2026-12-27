use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    cloudwatchomni_0, codeartifact_0, codebuild_0, codecatalyst_0, codecommit_0, codeconnections_0,
    codedeploy_0, codeguru_reviewer_0, codeguru_security_0, codeguruprofiler_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "cloudwatchomni",
            &[
                cloudwatchomni_0::part_0,
                cloudwatchomni_0::part_1,
                cloudwatchomni_0::part_2,
            ],
            &[cloudwatchomni_0::REVIEWS],
            cloudwatchomni_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codeartifact",
            &[codeartifact_0::part_0, codeartifact_0::part_1],
            &[codeartifact_0::REVIEWS],
            codeartifact_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codebuild",
            &[
                codebuild_0::part_0,
                codebuild_0::part_1,
                codebuild_0::part_2,
            ],
            &[codebuild_0::REVIEWS],
            codebuild_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("codecatalyst", &[codecatalyst_0::part_0], &[], &[])?,
        reviewed_service(
            "codecommit",
            &[codecommit_0::part_0, codecommit_0::part_1],
            &[codecommit_0::REVIEWS],
            codecommit_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codeconnections",
            &[codeconnections_0::part_0],
            &[],
            codeconnections_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codedeploy",
            &[codedeploy_0::part_0, codedeploy_0::part_1],
            &[codedeploy_0::REVIEWS],
            codedeploy_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "codeguru-reviewer",
            &[codeguru_reviewer_0::part_0],
            &[codeguru_reviewer_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "codeguru-security",
            &[codeguru_security_0::part_0],
            &[codeguru_security_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "codeguruprofiler",
            &[codeguruprofiler_0::part_0],
            &[codeguruprofiler_0::REVIEWS],
            codeguruprofiler_0::MODEL_DEFERRALS,
        )?,
    ])
}
