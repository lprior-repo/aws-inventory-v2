use super::support::*;

plans! { part_0 {
    ("DescribeCampaign", project!(
            super::regional_arn("campaign", "arn", None)?, ["arn"],
            exclude: paths(&["campaign.channelSubtypeConfig.email.defaultOutboundConfig.connectSourceEmailAddress", "campaign.channelSubtypeConfig.telephony.defaultOutboundConfig.connectSourcePhoneNumber"])?,
            expand: from_binding("id", "ListCampaigns", "id")?,
            tags: Some(path("tags")?))),
    arn_listing("ListCampaigns", "campaignSummaryList", "arn", "nextToken")?,
}}

model_deferrals! { pub(super),
    CreateCampaign, DeleteCampaign, DeleteCampaignChannelSubtypeConfig,
    DeleteCampaignCommunicationLimits, DeleteCampaignCommunicationTime, DeleteCampaignEntryLimits,
    DeleteConnectInstanceConfig, DeleteConnectInstanceIntegration, DeleteInstanceOnboardingJob,
    GetCampaignState, GetCampaignStateBatch, GetConnectInstanceConfig,
    GetInstanceCommunicationLimits, GetInstanceOnboardingJobStatus, ListConnectInstanceIntegrations,
    ListTagsForResource, PauseCampaign, PutConnectInstanceIntegration,
    PutInstanceCommunicationLimits, PutOutboundRequestBatch, PutProfileOutboundRequestBatch,
    ResumeCampaign, StartCampaign, StartInstanceOnboardingJob, StopCampaign, TagResource,
    UntagResource, UpdateCampaignChannelSubtypeConfig, UpdateCampaignCommunicationLimits,
    UpdateCampaignCommunicationTime, UpdateCampaignEntryLimits, UpdateCampaignFlowAssociation,
    UpdateCampaignName, UpdateCampaignSchedule, UpdateCampaignSource,
}
