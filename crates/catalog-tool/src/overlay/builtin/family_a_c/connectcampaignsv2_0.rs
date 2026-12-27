use super::support::*;

plans! { part_0 {
    ("DescribeCampaign", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("id", "ListCampaigns", "id")?,
            tags: Some(path("tags")?),
            queryable: vec![path("arn")?],
            exclude_response_members: vec![
                path(
                    "campaign.channelSubtypeConfig.email.defaultOutboundConfig.connectSourceEmailAddress",
                )?,
                path(
                    "campaign.channelSubtypeConfig.telephony.defaultOutboundConfig.connectSourcePhoneNumber",
                )?,
            ],
            ..super::regional_arn("campaign", "arn", None)?
        }),
    arn_listing("ListCampaigns", "campaignSummaryList", "arn", "nextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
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
