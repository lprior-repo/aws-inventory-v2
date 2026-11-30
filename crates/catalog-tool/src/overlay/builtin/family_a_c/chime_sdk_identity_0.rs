use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateAppInstance",
            deferred_missing_binding(
                &["Name", "ClientRequestToken"],
                "Creates an Amazon Chime SDK messaging AppInstance under an AWS account. Only SDK messaging customers use this API. CreateAppInstance supports idempotency behavior as described in the AWS API Standard. identity",
            ),
        ),
        (
            "CreateAppInstanceAdmin",
            deferred_missing_binding(
                &["AppInstanceAdminArn", "AppInstanceArn"],
                "Promotes an AppInstanceUser or AppInstanceBot to an AppInstanceAdmin . The promoted entity can perform the following actions. ChannelModerator actions across all channels in the AppInstance . DeleteChannelMessage actions. Only an…",
            ),
        ),
        (
            "CreateAppInstanceBot",
            deferred_missing_binding(
                &["AppInstanceArn", "ClientRequestToken", "Configuration"],
                "Creates a bot under an Amazon Chime AppInstance . The request consists of a unique Configuration and Name for that bot.",
            ),
        ),
        (
            "CreateAppInstanceUser",
            deferred_missing_binding(
                &[
                    "AppInstanceArn",
                    "AppInstanceUserId",
                    "Name",
                    "ClientRequestToken",
                ],
                "Creates a user under an Amazon Chime AppInstance . The request consists of a unique appInstanceUserId and Name for that user.",
            ),
        ),
        (
            "DeleteAppInstance",
            deferred_missing_binding(
                &["AppInstanceArn"],
                "Deletes an AppInstance and all associated data asynchronously.",
            ),
        ),
        (
            "DeleteAppInstanceAdmin",
            deferred_missing_binding(
                &["AppInstanceAdminArn", "AppInstanceArn"],
                "Demotes an AppInstanceAdmin to an AppInstanceUser or AppInstanceBot . This action does not delete the user.",
            ),
        ),
        (
            "DeleteAppInstanceBot",
            deferred_missing_binding(&["AppInstanceBotArn"], "Deletes an AppInstanceBot ."),
        ),
        (
            "DeleteAppInstanceUser",
            deferred_missing_binding(&["AppInstanceUserArn"], "Deletes an AppInstanceUser ."),
        ),
        (
            "DeregisterAppInstanceUserEndpoint",
            deferred_missing_binding(
                &["AppInstanceUserArn", "EndpointId"],
                "Deregisters an AppInstanceUserEndpoint .",
            ),
        ),
        ("DescribeAppInstance", denied(DenyReason::Content)),
        (
            "DescribeAppInstanceAdmin",
            deferred_missing_binding(
                &["AppInstanceAdminArn", "AppInstanceArn"],
                "Returns the full details of an AppInstanceAdmin .",
            ),
        ),
        ("DescribeAppInstanceBot", denied(DenyReason::Content)),
        ("DescribeAppInstanceUser", denied(DenyReason::Content)),
        (
            "DescribeAppInstanceUserEndpoint",
            deferred_missing_binding(
                &["AppInstanceUserArn", "EndpointId"],
                "Returns the full details of an AppInstanceUserEndpoint .",
            ),
        ),
        (
            "GetAppInstanceRetentionSettings",
            deferred_missing_binding(
                &["AppInstanceArn"],
                "Gets the retention settings for an AppInstance .",
            ),
        ),
        (
            "ListAppInstanceAdmins",
            deferred_missing_binding(
                &["AppInstanceArn"],
                "Returns a list of the administrators in the AppInstance .",
            ),
        ),
        ("ListAppInstanceBots", denied(DenyReason::Content)),
        (
            "ListAppInstanceUserEndpoints",
            deferred_missing_binding(
                &["AppInstanceUserArn"],
                "Lists all the AppInstanceUserEndpoints created under a single AppInstanceUser .",
            ),
        ),
        ("ListAppInstanceUsers", denied(DenyReason::Content)),
        ("ListAppInstances", denied(DenyReason::Content)),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists the tags applied to an Amazon Chime SDK identity resource.",
            ),
        ),
        (
            "PutAppInstanceRetentionSettings",
            deferred_missing_binding(
                &["AppInstanceArn", "AppInstanceRetentionSettings"],
                "Sets the amount of time in days that a given AppInstance retains data.",
            ),
        ),
        (
            "PutAppInstanceUserExpirationSettings",
            deferred_missing_binding(
                &["AppInstanceUserArn"],
                "Sets the number of days before the AppInstanceUser is automatically deleted. A background process deletes expired AppInstanceUsers within 6 hours of expiration. Actual deletion times may vary. Expired AppInstanceUsers that have…",
            ),
        ),
        (
            "RegisterAppInstanceUserEndpoint",
            deferred_missing_binding(
                &[
                    "AppInstanceUserArn",
                    "Type",
                    "ResourceArn",
                    "EndpointAttributes",
                    "ClientRequestToken",
                ],
                "Registers an endpoint under an Amazon Chime AppInstanceUser . The endpoint receives messages for a user. For push notifications, the endpoint is a mobile device used to receive mobile push notifications for a user.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Applies the specified tags to the specified Amazon Chime SDK identity resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Removes the specified tags from the specified Amazon Chime SDK identity resource.",
            ),
        ),
        (
            "UpdateAppInstance",
            deferred_missing_binding(
                &["AppInstanceArn", "Name", "Metadata"],
                "Updates AppInstance metadata.",
            ),
        ),
        (
            "UpdateAppInstanceBot",
            deferred_missing_binding(
                &["AppInstanceBotArn", "Name", "Metadata"],
                "Updates the name and metadata of an AppInstanceBot .",
            ),
        ),
        (
            "UpdateAppInstanceUser",
            deferred_missing_binding(
                &["AppInstanceUserArn", "Name", "Metadata"],
                "Updates the details of an AppInstanceUser . You can update names and metadata.",
            ),
        ),
        (
            "UpdateAppInstanceUserEndpoint",
            deferred_missing_binding(
                &["AppInstanceUserArn", "EndpointId"],
                "Updates the details of an AppInstanceUserEndpoint . You can update the name and AllowMessage values.",
            ),
        ),
    ])
}
