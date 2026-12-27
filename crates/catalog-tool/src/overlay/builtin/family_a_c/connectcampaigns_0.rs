use super::support::*;

plans! { part_0 {
    ("DescribeCampaign", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("id", "ListCampaigns", "id")?,
            tags: Some(path("tags")?),
            queryable: vec![path("arn")?],
            exclude_response_members: vec![path(
                "campaign.outboundCallConfig.connectSourcePhoneNumber",
            )?],
            ..super::regional_arn("campaign", "arn", None)?
        }),
    arn_listing("ListCampaigns", "campaignSummaryList", "arn", "nextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CreateCampaign, DeleteCampaign, DeleteConnectInstanceConfig, DeleteInstanceOnboardingJob,
    GetCampaignState, GetCampaignStateBatch, GetConnectInstanceConfig,
    GetInstanceOnboardingJobStatus, ListTagsForResource, PauseCampaign, PutDialRequestBatch,
    ResumeCampaign, StartCampaign, StartInstanceOnboardingJob, StopCampaign, TagResource,
    UntagResource, UpdateCampaignDialerConfig, UpdateCampaignName, UpdateCampaignOutboundCallConfig,
}
