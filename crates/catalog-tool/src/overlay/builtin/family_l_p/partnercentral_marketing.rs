use super::policy::{Group, compile};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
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
        "No reviewed campaign resource identity or safe inventory projection is available; campaign content and social connections may contain sensitive data.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-marketing", GROUPS, &[])
}
