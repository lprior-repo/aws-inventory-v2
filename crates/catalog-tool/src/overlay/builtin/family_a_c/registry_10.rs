use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    config_service_0, connect_0, connect_1, connect_2, connect_3, connect_contact_lens_0,
    connectcampaigns_0, connectcampaignsv2_0, connectcases_0, connecthealth_0,
    connectparticipant_0, continuum_0, controlcatalog_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "config-service",
            &[
                config_service_0::part_0,
                config_service_0::part_1,
                config_service_0::part_2,
            ],
            &[config_service_0::REVIEWS],
            config_service_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "connect",
            &[
                connect_3::part_0,
                connect_3::part_1,
                connect_1::part_0,
                connect_1::part_1,
                connect_1::part_2,
                connect_2::part_1,
            ],
            &[
                connect_0::REVIEWS,
                connect_3::REVIEWS,
                connect_1::REVIEWS,
                connect_2::REVIEWS,
            ],
            connect_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "connect-contact-lens",
            &[connect_contact_lens_0::part_0],
            &[],
            &[],
        )?,
        reviewed_service(
            "connectcampaigns",
            &[connectcampaigns_0::part_0],
            &[],
            connectcampaigns_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "connectcampaignsv2",
            &[connectcampaignsv2_0::part_0],
            &[],
            connectcampaignsv2_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "connectcases",
            &[connectcases_0::part_0, connectcases_0::part_1],
            &[connectcases_0::REVIEWS],
            connectcases_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "connecthealth",
            &[connecthealth_0::part_0],
            &[connecthealth_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "connectparticipant",
            &[],
            &[connectparticipant_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "continuum",
            &[continuum_0::part_0],
            &[continuum_0::REVIEWS],
            continuum_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("controlcatalog", &[controlcatalog_0::part_0], &[], &[])?,
    ])
}
