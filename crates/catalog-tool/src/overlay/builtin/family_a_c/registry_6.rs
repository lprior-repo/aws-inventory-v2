use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    chime_sdk_identity_0, chime_sdk_media_pipelines_0, chime_sdk_meetings_0, chime_sdk_messaging_0,
    chime_sdk_voice_0, cleanrooms_0, cleanroomsml_0, cloud9_0, cloudcontrol_0, clouddirectory_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "chime-sdk-identity",
            &[chime_sdk_identity_0::part_0],
            &[chime_sdk_identity_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "chime-sdk-media-pipelines",
            &[
                chime_sdk_media_pipelines_0::part_0,
                chime_sdk_media_pipelines_0::part_1,
            ],
            &[chime_sdk_media_pipelines_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "chime-sdk-meetings",
            &[chime_sdk_meetings_0::part_0],
            &[chime_sdk_meetings_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "chime-sdk-messaging",
            &[chime_sdk_messaging_0::part_0],
            &[chime_sdk_messaging_0::REVIEWS],
            chime_sdk_messaging_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "chime-sdk-voice",
            &[
                chime_sdk_voice_0::part_0,
                chime_sdk_voice_0::part_1,
                chime_sdk_voice_0::part_2,
            ],
            &[chime_sdk_voice_0::REVIEWS],
            chime_sdk_voice_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cleanrooms",
            &[
                cleanrooms_0::part_0,
                cleanrooms_0::part_1,
                cleanrooms_0::part_2,
            ],
            &[cleanrooms_0::REVIEWS],
            cleanrooms_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "cleanroomsml",
            &[cleanroomsml_0::part_0, cleanroomsml_0::part_1],
            &[cleanroomsml_0::REVIEWS],
            &[],
        )?,
        reviewed_service("cloud9", &[cloud9_0::part_0], &[cloud9_0::REVIEWS], &[])?,
        reviewed_service(
            "cloudcontrol",
            &[cloudcontrol_0::part_0],
            &[cloudcontrol_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "clouddirectory",
            &[clouddirectory_0::part_0, clouddirectory_0::part_1],
            &[clouddirectory_0::REVIEWS],
            clouddirectory_0::MODEL_DEFERRALS,
        )?,
    ])
}
