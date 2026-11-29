use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateCampaign",
            deferred_missing_binding(
                &["name", "connectInstanceId"],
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
            "DeleteCampaignChannelSubtypeConfig",
            deferred_missing_binding(
                &["id", "channelSubtype"],
                "Deletes the channel subtype config of a campaign. This API is idempotent.",
            ),
        ),
        (
            "DeleteCampaignCommunicationLimits",
            deferred_missing_binding(
                &["id", "config"],
                "Deletes the communication limits config for a campaign. This API is idempotent.",
            ),
        ),
        (
            "DeleteCampaignCommunicationTime",
            deferred_missing_binding(
                &["id", "config"],
                "Deletes the communication time config for a campaign. This API is idempotent.",
            ),
        ),
        (
            "DeleteCampaignEntryLimits",
            deferred_missing_binding(
                &["id"],
                "Deletes the entry limits config for a campaign. This API is idempotent.",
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
            "DeleteConnectInstanceIntegration",
            deferred_missing_binding(
                &["connectInstanceId", "integrationIdentifier"],
                "Delete the integration for the specified Amazon Connect instance.",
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
            "GetInstanceCommunicationLimits",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Get the instance communication limits.",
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
            "ListConnectInstanceIntegrations",
            deferred_missing_binding(
                &["connectInstanceId"],
                "Provides summary information about the integration under the specified Connect instance.",
            ),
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
            "PutConnectInstanceIntegration",
            deferred_missing_binding(
                &["connectInstanceId", "integrationConfig"],
                "Put or update the integration for the specified Amazon Connect instance.",
            ),
        ),
        (
            "PutInstanceCommunicationLimits",
            deferred_missing_binding(
                &["connectInstanceId", "communicationLimitsConfig"],
                "Put the instance communication limits. This API is idempotent.",
            ),
        ),
        (
            "PutOutboundRequestBatch",
            deferred_missing_binding(
                &["id", "outboundRequests"],
                "Creates outbound requests for the specified campaign Amazon Connect account. This API is idempotent.",
            ),
        ),
        (
            "PutProfileOutboundRequestBatch",
            deferred_missing_binding(
                &["id", "profileOutboundRequests"],
                "Takes in a list of profile outbound requests to be placed as part of an outbound campaign. This API is idempotent.",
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
            "UpdateCampaignChannelSubtypeConfig",
            deferred_missing_binding(
                &["id", "channelSubtypeConfig"],
                "Updates the channel subtype config of a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignCommunicationLimits",
            deferred_missing_binding(
                &["id", "communicationLimitsOverride"],
                "Updates the communication limits config for a campaign. This API is idempotent.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateCampaignCommunicationTime",
            deferred_missing_binding(
                &["id", "communicationTimeConfig"],
                "Updates the communication time config for a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignEntryLimits",
            deferred_missing_binding(
                &["id", "entryLimitsConfig"],
                "Updates the entry limits config for a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignFlowAssociation",
            deferred_missing_binding(
                &["id", "connectCampaignFlowArn"],
                "Updates the campaign flow associated with a campaign. This API is idempotent.",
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
            "UpdateCampaignSchedule",
            deferred_missing_binding(
                &["id", "schedule"],
                "Updates the schedule for a campaign. This API is idempotent.",
            ),
        ),
        (
            "UpdateCampaignSource",
            deferred_missing_binding(
                &["id", "source"],
                "Updates the campaign source with a campaign. This API is idempotent.",
            ),
        ),
    ])
}
