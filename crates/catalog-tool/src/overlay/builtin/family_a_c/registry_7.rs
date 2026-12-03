use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "cloudformation",
            [
                super::cloudformation_0::part_0()?,
                super::cloudformation_1::part_1()?,
                super::cloudformation_2::part_2()?,
            ],
            super::cloudformation_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cloudfront-keyvaluestore",
            [super::cloudfront_keyvaluestore_0::part_0()?],
        )?,
        super::support::model_deferred_service(
            "cloudextensions",
            [super::cloudextensions_0::part_0()?],
            super::cloudextensions_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cloudhsm",
            [super::cloudhsm_0::part_0()?, super::cloudhsm_0::part_1()?],
        )?,
        reviewed_service("cloudhsm-v2", [super::cloudhsm_v2_0::part_0()?])?,
        reviewed_service("cloudsearch", [super::cloudsearch_0::part_0()?])?,
        reviewed_service(
            "cloudsearch-domain",
            [super::cloudsearch_domain_0::part_0()?],
        )?,
        super::support::model_deferred_service(
            "cloudtrail",
            [
                super::cloudtrail_0::part_0()?,
                super::cloudtrail_0::part_1()?,
                super::cloudtrail_0::part_2()?,
            ],
            super::cloudtrail_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("cloudtrail-data", [super::cloudtrail_data_0::part_0()?])?,
        super::support::model_deferred_service(
            "cloudwatch-events",
            [
                super::cloudwatch_events_0::part_0()?,
                super::cloudwatch_events_0::part_1()?,
                super::cloudwatch_events_0::part_2()?,
            ],
            super::cloudwatch_events_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "cloudwatch-logs",
            [
                super::cloudwatch_logs_0::part_0()?,
                super::cloudwatch_logs_0::part_1()?,
                super::cloudwatch_logs_0::part_2()?,
                super::cloudwatch_logs_0::part_3()?,
                super::cloudwatch_logs_0::part_4()?,
            ],
            super::cloudwatch_logs_0::MODEL_DEFERRALS,
        )?,
    ])
}
