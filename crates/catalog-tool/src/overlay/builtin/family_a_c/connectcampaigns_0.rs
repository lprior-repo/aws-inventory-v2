use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateCampaign",
            deferred_missing_binding(
                &[
                    "name",
                    "connectInstanceId",
                    "dialerConfig",
                    "outboundCallConfig",
                ],
                "Creates a campaign for the specified Amazon Connect account. This API is idempotent.",
            ),
        ),
        (
            "DeleteCampaign",
            deferred_missing_binding(
                &["id"],
                "Deletes a campaign from the specified Amazon Connect account.",
            ),
        ),
        (
            "DeleteConnectInstanceConfig",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Deletes a connect instance config from the specified AWS account.",
            ),
        ),
        (
            "DeleteInstanceOnboardingJob",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Delete the Connect Campaigns onboarding job for the specified Amazon Connect instance.",
            ),
        ),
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
                ..read(
                    "campaign",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetCampaignState",
            deferred_missing_binding(
                &["id"],
                "Get state of a campaign for the specified Amazon Connect account.",
            ),
        ),
        (
            "GetCampaignStateBatch",
            deferred_missing_binding(
                &["campaignIds"],
                "Get state of campaigns for the specified Amazon Connect account.",
            ),
        ),
        (
            "GetConnectInstanceConfig",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Get the specific Connect instance config.",
            ),
        ),
        (
            "GetInstanceOnboardingJobStatus",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Get the specific instance onboarding job status.",
            ),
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
        (
            "ListTagsForResource",
            deferred_missing_binding(&["arn"], "List tags for a resource."),
        ),
        (
            "PauseCampaign",
            deferred_missing_binding(
                &["id"],
                "Pauses a campaign for the specified Amazon Connect account.",
            ),
        ),
        (
            "PutDialRequestBatch",
            deferred_missing_binding(
                &["id", "dialRequests"],
                "Creates dials requests for the specified campaign Amazon Connect account. This API is idempotent.",
            ),
        ),
        (
            "ResumeCampaign",
            deferred_missing_binding(
                &["id"],
                "Stops a campaign for the specified Amazon Connect account.",
            ),
        ),
        (
            "StartCampaign",
            deferred_missing_binding(
                &["id"],
                "Starts a campaign for the specified Amazon Connect account.",
            ),
        ),
        (
            "StartInstanceOnboardingJob",
            deferred_missing_binding(
                &["connectInstanceId", "encryptionConfig"],
                "Onboard the specific Amazon Connect instance to Connect Campaigns.",
            ),
        ),
        (
            "StopCampaign",
            deferred_missing_binding(
                &["id"],
                "Stops a campaign for the specified Amazon Connect account.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(&["arn", "tags"], "Tag a resource."),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["arn", "tagKeys"], "Untag a resource."),
        ),
        (
            "UpdateCampaignDialerConfig",
            deferred_missing_binding(
                &["id", "dialerConfig"],
                "Updates the dialer config of a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignName",
            deferred_missing_binding(
                &["id", "name"],
                "Updates the name of a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignOutboundCallConfig",
            deferred_missing_binding(
                &["id"],
                "Updates the outbound call config of a campaign. This API is idempotent.",
            ),
        ),
    ])
}
