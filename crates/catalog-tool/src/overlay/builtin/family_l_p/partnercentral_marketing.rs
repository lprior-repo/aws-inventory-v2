use super::policy::{Group, compile};
use crate::classes::DenyReason;
use crate::overlay::{NameError, OverlayClass, ServiceOverlay};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "BatchCreateCampaignAsset",
            "CreateCampaign",
            "CreateSocialConnectionAuthorizationUrl",
            "DeactivateCampaignAsset",
            "DeleteCampaign",
            "DeleteCampaignAsset",
            "DeleteSocialConnection",
            "StartCampaignAssetActivationTask",
            "StartCampaignAssetExportTask",
            "TagResource",
            "UntagResource",
            "UpdateCampaign",
            "UpdateCampaignAsset",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "GetCampaign",
            "GetCampaignAsset",
            "GetCampaignAssetActivationTask",
            "GetCampaignAssetExportTask",
            "GetCampaignTemplate",
            "ListCampaignAssets",
            "ListCampaigns",
            "ListSocialConnections",
            "ListTagsForResource",
            "SearchCampaignTemplates",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "No reviewed campaign resource identity or safe inventory projection is available; campaign content and social connections may contain sensitive data.",
        ),
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-marketing", GROUPS, &[])
}
