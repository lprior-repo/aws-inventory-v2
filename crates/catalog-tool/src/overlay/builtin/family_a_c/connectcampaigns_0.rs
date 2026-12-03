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
                exclude_response_members: vec![path(
                    "campaign.outboundCallConfig.connectSourcePhoneNumber",
                )?],
                ..super::regional_arn("campaign", "arn", None)?
            },
        ),
        (
            "ListCampaigns",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn(
                    "campaignSummaryList",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateCampaign",
    "DeleteCampaign",
    "DeleteConnectInstanceConfig",
    "DeleteInstanceOnboardingJob",
    "GetCampaignState",
    "GetCampaignStateBatch",
    "GetConnectInstanceConfig",
    "GetInstanceOnboardingJobStatus",
    "ListTagsForResource",
    "PauseCampaign",
    "PutDialRequestBatch",
    "ResumeCampaign",
    "StartCampaign",
    "StartInstanceOnboardingJob",
    "StopCampaign",
    "TagResource",
    "UntagResource",
    "UpdateCampaignDialerConfig",
    "UpdateCampaignName",
    "UpdateCampaignOutboundCallConfig",
];
