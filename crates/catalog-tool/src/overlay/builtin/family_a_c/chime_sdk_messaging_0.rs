use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateChannel",
            &[
                "AppInstanceArn",
                "Name",
                "ClientRequestToken",
                "ChimeBearer",
            ],
            "Creates a channel to which you can add users and send messages. Restriction : You can't change a channel's privacy. The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that…",
        ),
        reviewed_missing_binding(
            "CreateChannelBan",
            &["ChannelArn", "MemberArn", "ChimeBearer"],
            "Permanently bans a member from a channel. Moderators can't add banned members to a channel. To undo a ban, you first have to DeleteChannelBan , and then CreateChannelMembership . Bans are cleaned up when you delete users or…",
        ),
        reviewed_missing_binding(
            "CreateChannelModerator",
            &["ChannelArn", "ChannelModeratorArn", "ChimeBearer"],
            "Creates a new ChannelModerator . A channel moderator can: Add and remove other members of the channel. Add and remove other moderators of the channel. Add and remove user bans for the channel. Redact messages in the channel. List…",
        ),
        reviewed_missing_binding(
            "DeleteChannelMessage",
            &["ChannelArn", "MessageId", "ChimeBearer"],
            "Deletes a channel message. Only admins can perform this action. Deletion makes messages inaccessible immediately. A background process deletes any revisions created by UpdateChannelMessage . The x-amz-chime-bearer request header…",
        ),
        reviewed_missing_binding(
            "DeleteMessagingStreamingConfigurations",
            &["AppInstanceArn"],
            "Deletes the streaming configurations for an AppInstance . For more information, see Streaming messaging data in the Amazon Chime SDK Developer Guide .",
        ),
        reviewed_missing_binding(
            "DescribeChannel",
            &["ChannelArn", "ChimeBearer"],
            "Returns the full details of a channel in an Amazon Chime AppInstance . The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that makes the API call as the value in the header.",
        ),
        reviewed_missing_binding(
            "DescribeChannelFlow",
            &["ChannelFlowArn"],
            "Returns the full details of a channel flow in an Amazon Chime AppInstance . This is a developer API.",
        ),
        reviewed_missing_binding(
            "DescribeChannelMembershipForAppInstanceUser",
            &["ChannelArn", "AppInstanceUserArn", "ChimeBearer"],
            "Returns the details of a channel based on the membership of the specified AppInstanceUser or AppInstanceBot . The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that makes the…",
        ),
        reviewed_missing_binding(
            "DescribeChannelModeratedByAppInstanceUser",
            &["ChannelArn", "AppInstanceUserArn", "ChimeBearer"],
            "Returns the full details of a channel moderated by the specified AppInstanceUser or AppInstanceBot . The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that makes the API call…",
        ),
        reviewed_missing_binding(
            "GetChannelMessageStatus",
            &["ChannelArn", "MessageId", "ChimeBearer"],
            "Gets message status for a specified messageId . Use this API to determine the intermediate status of messages going through channel flow processing. The API provides an alternative to retrieving message status if the event was…",
        ),
        (
            "GetMessagingSessionEndpoint",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Endpoint; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: The details of the endpoint for the messaging session.",
            ),
        ),
        reviewed_missing_binding(
            "GetMessagingStreamingConfigurations",
            &["AppInstanceArn"],
            "Retrieves the data streaming configuration for an AppInstance . For more information, see Streaming messaging data in the Amazon Chime SDK Developer Guide .",
        ),
        ("ListChannelMessages", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "ListChannelsModeratedByAppInstanceUser",
            &["ChimeBearer"],
            "A list of the channels moderated by an AppInstanceUser . The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that makes the API call as the value in the header.",
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "PutMessagingStreamingConfigurations",
            &["AppInstanceArn", "StreamingConfigurations"],
            "Sets the data streaming configuration for an AppInstance . For more information, see Streaming messaging data in the Amazon Chime SDK Developer Guide .",
        ),
        reviewed_missing_binding(
            "UpdateChannel",
            &["ChannelArn", "ChimeBearer"],
            "Update a channel's attributes. Restriction : You can't change a channel's privacy. The x-amz-chime-bearer request header is mandatory. Use the ARN of the AppInstanceUser or AppInstanceBot that makes the API call as the value in…",
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateChannelFlow",
    "BatchCreateChannelMembership",
    "ChannelFlowCallback",
    "CreateChannelFlow",
    "CreateChannelMembership",
    "DeleteChannel",
    "DeleteChannelBan",
    "DeleteChannelFlow",
    "DeleteChannelMembership",
    "DeleteChannelModerator",
    "DescribeChannelBan",
    "DescribeChannelMembership",
    "DescribeChannelModerator",
    "DisassociateChannelFlow",
    "GetChannelMembershipPreferences",
    "GetChannelMessage",
    "ListChannelBans",
    "ListChannelFlows",
    "ListChannelMemberships",
    "ListChannelMembershipsForAppInstanceUser",
    "ListChannelModerators",
    "ListChannels",
    "ListChannelsAssociatedWithChannelFlow",
    "ListSubChannels",
    "ListTagsForResource",
    "PutChannelExpirationSettings",
    "PutChannelMembershipPreferences",
    "RedactChannelMessage",
    "SearchChannels",
    "SendChannelMessage",
    "TagResource",
    "UntagResource",
    "UpdateChannelFlow",
    "UpdateChannelMessage",
    "UpdateChannelReadMarker",
];
