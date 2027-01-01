service_policy! { "connectcampaigns";
    calls plans [
        ("DescribeCampaign", project!(
                super::regional_arn("campaign", "arn", &None)?, ["arn"],
                exclude: paths(&["campaign.outboundCallConfig.connectSourcePhoneNumber"])?,
                expand: from_binding("id", "ListCampaigns", "id")?,
                tags: Some(path("tags")?))),
        arn_listing("ListCampaigns", "campaignSummaryList", "arn", "nextToken")?,
    ]
    model [
        CreateCampaign, DeleteCampaign, DeleteConnectInstanceConfig, DeleteInstanceOnboardingJob,
        GetCampaignState, GetCampaignStateBatch, GetConnectInstanceConfig,
        GetInstanceOnboardingJobStatus, ListTagsForResource, PauseCampaign, PutDialRequestBatch,
        ResumeCampaign, StartCampaign, StartInstanceOnboardingJob, StopCampaign, TagResource,
        UntagResource, UpdateCampaignDialerConfig, UpdateCampaignName, UpdateCampaignOutboundCallConfig,
    ]
}
