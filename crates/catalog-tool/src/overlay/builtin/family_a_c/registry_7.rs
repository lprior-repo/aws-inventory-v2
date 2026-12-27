use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    cloudextensions_0, cloudformation_0, cloudformation_1, cloudformation_2,
    cloudfront_keyvaluestore_0, cloudhsm_0, cloudhsm_v2_0, cloudsearch_0, cloudsearch_domain_0,
    cloudtrail_0, cloudtrail_data_0, cloudwatch_events_0, cloudwatch_logs_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "cloudformation",
            &[
                cloudformation_0::part_0,
                cloudformation_1::part_1,
                cloudformation_2::part_2,
            ],
            &[
                cloudformation_0::REVIEWS,
                cloudformation_1::REVIEWS,
                cloudformation_2::REVIEWS,
            ],
            cloudformation_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cloudfront-keyvaluestore",
            &[cloudfront_keyvaluestore_0::part_0],
            &[cloudfront_keyvaluestore_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cloudextensions",
            &[cloudextensions_0::part_0],
            &[],
            cloudextensions_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cloudhsm",
            &[cloudhsm_0::part_0, cloudhsm_0::part_1],
            &[cloudhsm_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cloudhsm-v2",
            &[cloudhsm_v2_0::part_0],
            &[cloudhsm_v2_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cloudsearch",
            &[cloudsearch_0::part_0],
            &[cloudsearch_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cloudsearch-domain",
            &[],
            &[cloudsearch_domain_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cloudtrail",
            &[cloudtrail_0::part_0, cloudtrail_0::part_1],
            &[cloudtrail_0::REVIEWS],
            cloudtrail_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("cloudtrail-data", &[cloudtrail_data_0::part_0], &[], &[])?,
        reviewed_service(
            "cloudwatch-events",
            &[cloudwatch_events_0::part_0, cloudwatch_events_0::part_1],
            &[cloudwatch_events_0::REVIEWS],
            cloudwatch_events_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cloudwatch-logs",
            &[
                cloudwatch_logs_0::part_0,
                cloudwatch_logs_0::part_1,
                cloudwatch_logs_0::part_2,
                cloudwatch_logs_0::part_3,
            ],
            &[cloudwatch_logs_0::REVIEWS],
            cloudwatch_logs_0::MODEL_DEFERRALS,
        )?,
    ])
}
