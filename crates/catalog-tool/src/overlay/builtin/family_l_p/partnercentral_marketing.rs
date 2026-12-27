use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            BatchCreateCampaignAsset,
            CreateCampaign,
            CreateSocialConnectionAuthorizationUrl,
            DeactivateCampaignAsset,
            DeleteCampaign,
            DeleteCampaignAsset,
            DeleteSocialConnection,
            StartCampaignAssetActivationTask,
            StartCampaignAssetExportTask,
            TagResource,
            UntagResource,
            UpdateCampaign,
            UpdateCampaignAsset
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetCampaign,
            GetCampaignAsset,
            GetCampaignAssetActivationTask,
            GetCampaignAssetExportTask,
            GetCampaignTemplate,
            ListCampaignAssets,
            ListCampaigns,
            ListSocialConnections,
            ListTagsForResource,
            SearchCampaignTemplates
        ],
        "No reviewed campaign resource identity or safe inventory projection is available; campaign content and social connections may contain sensitive data.",
    ),
];

define_overlay!("partnercentral-marketing", GROUPS, &[]);
