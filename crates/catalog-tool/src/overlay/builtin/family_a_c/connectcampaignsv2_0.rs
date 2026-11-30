use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeCampaign",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("id")?,
                    Binding::From {
                        operation: name("ListCampaigns")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                ..read(
                    "campaign",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListCampaigns",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "campaignSummaryList",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateCampaign",
    "DeleteCampaign",
    "DeleteCampaignChannelSubtypeConfig",
    "DeleteCampaignCommunicationLimits",
    "DeleteCampaignCommunicationTime",
    "DeleteCampaignEntryLimits",
    "DeleteConnectInstanceConfig",
    "DeleteConnectInstanceIntegration",
    "DeleteInstanceOnboardingJob",
    "GetCampaignState",
    "GetCampaignStateBatch",
    "GetConnectInstanceConfig",
    "GetInstanceCommunicationLimits",
    "GetInstanceOnboardingJobStatus",
    "ListConnectInstanceIntegrations",
    "ListTagsForResource",
    "PauseCampaign",
    "PutConnectInstanceIntegration",
    "PutInstanceCommunicationLimits",
    "PutOutboundRequestBatch",
    "PutProfileOutboundRequestBatch",
    "ResumeCampaign",
    "StartCampaign",
    "StartInstanceOnboardingJob",
    "StopCampaign",
    "TagResource",
    "UntagResource",
    "UpdateCampaignChannelSubtypeConfig",
    "UpdateCampaignCommunicationLimits",
    "UpdateCampaignCommunicationTime",
    "UpdateCampaignEntryLimits",
    "UpdateCampaignFlowAssociation",
    "UpdateCampaignName",
    "UpdateCampaignSchedule",
    "UpdateCampaignSource",
];
