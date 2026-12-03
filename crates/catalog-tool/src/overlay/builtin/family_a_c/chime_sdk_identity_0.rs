use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateAppInstance",
            &["Name", "ClientRequestToken"],
            "Creates an Amazon Chime SDK messaging AppInstance under an AWS account. Only SDK messaging customers use this API. CreateAppInstance supports idempotency behavior as described in the AWS API Standard. identity",
        ),
        reviewed_missing_binding(
            "CreateAppInstanceAdmin",
            &["AppInstanceAdminArn", "AppInstanceArn"],
            "Promotes an AppInstanceUser or AppInstanceBot to an AppInstanceAdmin . The promoted entity can perform the following actions. ChannelModerator actions across all channels in the AppInstance . DeleteChannelMessage actions. Only an…",
        ),
        reviewed_missing_binding(
            "CreateAppInstanceBot",
            &["AppInstanceArn", "ClientRequestToken", "Configuration"],
            "Creates a bot under an Amazon Chime AppInstance . The request consists of a unique Configuration and Name for that bot.",
        ),
        reviewed_missing_binding(
            "CreateAppInstanceUser",
            &[
                "AppInstanceArn",
                "AppInstanceUserId",
                "Name",
                "ClientRequestToken",
            ],
            "Creates a user under an Amazon Chime AppInstance . The request consists of a unique appInstanceUserId and Name for that user.",
        ),
        reviewed_missing_binding(
            "DeleteAppInstance",
            &["AppInstanceArn"],
            "Deletes an AppInstance and all associated data asynchronously.",
        ),
        reviewed_missing_binding(
            "DeleteAppInstanceAdmin",
            &["AppInstanceAdminArn", "AppInstanceArn"],
            "Demotes an AppInstanceAdmin to an AppInstanceUser or AppInstanceBot . This action does not delete the user.",
        ),
        (
            "DeleteAppInstanceBot",
            deferred_missing_binding(&["AppInstanceBotArn"], "Deletes an AppInstanceBot ."),
        ),
        (
            "DeleteAppInstanceUser",
            deferred_missing_binding(&["AppInstanceUserArn"], "Deletes an AppInstanceUser ."),
        ),
        reviewed_missing_binding(
            "DeregisterAppInstanceUserEndpoint",
            &["AppInstanceUserArn", "EndpointId"],
            "Deregisters an AppInstanceUserEndpoint .",
        ),
        ("DescribeAppInstance", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "DescribeAppInstanceAdmin",
            &["AppInstanceAdminArn", "AppInstanceArn"],
            "Returns the full details of an AppInstanceAdmin .",
        ),
        ("DescribeAppInstanceBot", denied(DenyReason::Content)),
        ("DescribeAppInstanceUser", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "DescribeAppInstanceUserEndpoint",
            &["AppInstanceUserArn", "EndpointId"],
            "Returns the full details of an AppInstanceUserEndpoint .",
        ),
        reviewed_missing_binding(
            "GetAppInstanceRetentionSettings",
            &["AppInstanceArn"],
            "Gets the retention settings for an AppInstance .",
        ),
        reviewed_missing_binding(
            "ListAppInstanceAdmins",
            &["AppInstanceArn"],
            "Returns a list of the administrators in the AppInstance .",
        ),
        ("ListAppInstanceBots", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "ListAppInstanceUserEndpoints",
            &["AppInstanceUserArn"],
            "Lists all the AppInstanceUserEndpoints created under a single AppInstanceUser .",
        ),
        ("ListAppInstanceUsers", denied(DenyReason::Content)),
        ("ListAppInstances", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Lists the tags applied to an Amazon Chime SDK identity resource.",
        ),
        reviewed_missing_binding(
            "PutAppInstanceRetentionSettings",
            &["AppInstanceArn", "AppInstanceRetentionSettings"],
            "Sets the amount of time in days that a given AppInstance retains data.",
        ),
        reviewed_missing_binding(
            "PutAppInstanceUserExpirationSettings",
            &["AppInstanceUserArn"],
            "Sets the number of days before the AppInstanceUser is automatically deleted. A background process deletes expired AppInstanceUsers within 6 hours of expiration. Actual deletion times may vary. Expired AppInstanceUsers that have…",
        ),
        reviewed_missing_binding(
            "RegisterAppInstanceUserEndpoint",
            &[
                "AppInstanceUserArn",
                "Type",
                "ResourceArn",
                "EndpointAttributes",
                "ClientRequestToken",
            ],
            "Registers an endpoint under an Amazon Chime AppInstanceUser . The endpoint receives messages for a user. For push notifications, the endpoint is a mobile device used to receive mobile push notifications for a user.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "Tags"],
            "Applies the specified tags to the specified Amazon Chime SDK identity resource.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Removes the specified tags from the specified Amazon Chime SDK identity resource.",
        ),
        reviewed_missing_binding(
            "UpdateAppInstance",
            &["AppInstanceArn", "Name", "Metadata"],
            "Updates AppInstance metadata.",
        ),
        reviewed_missing_binding(
            "UpdateAppInstanceBot",
            &["AppInstanceBotArn", "Name", "Metadata"],
            "Updates the name and metadata of an AppInstanceBot .",
        ),
        reviewed_missing_binding(
            "UpdateAppInstanceUser",
            &["AppInstanceUserArn", "Name", "Metadata"],
            "Updates the details of an AppInstanceUser . You can update names and metadata.",
        ),
        reviewed_missing_binding(
            "UpdateAppInstanceUserEndpoint",
            &["AppInstanceUserArn", "EndpointId"],
            "Updates the details of an AppInstanceUserEndpoint . You can update the name and AllowMessage values.",
        ),
    ])
}
