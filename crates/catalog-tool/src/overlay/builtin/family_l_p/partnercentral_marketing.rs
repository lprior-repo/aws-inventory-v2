use crate::classes::DenyReason;

define_overlay! { "partnercentral-marketing";
    deny(DenyReason::Mutating) => [
        BatchCreateCampaignAsset, CreateCampaign, CreateSocialConnectionAuthorizationUrl,
        DeactivateCampaignAsset, DeleteCampaign, DeleteCampaignAsset, DeleteSocialConnection,
        StartCampaignAssetActivationTask, StartCampaignAssetExportTask, TagResource, UntagResource,
        UpdateCampaign, UpdateCampaignAsset,
    ],
    defer("No reviewed campaign resource identity or safe inventory projection is available; campaign content and social connections may contain sensitive data.") => [
        GetCampaign, GetCampaignAsset, GetCampaignAssetActivationTask, GetCampaignAssetExportTask,
        GetCampaignTemplate, ListCampaignAssets, ListCampaigns, ListSocialConnections,
        ListTagsForResource, SearchCampaignTemplates,
    ],
}
