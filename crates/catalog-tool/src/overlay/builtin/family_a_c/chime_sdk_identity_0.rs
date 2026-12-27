use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DescribeAppInstance", denied(DenyReason::Content)),
        ("DescribeAppInstanceBot", denied(DenyReason::Content)),
        ("DescribeAppInstanceUser", denied(DenyReason::Content)),
        ("ListAppInstanceBots", denied(DenyReason::Content)),
        ("ListAppInstanceUsers", denied(DenyReason::Content)),
        ("ListAppInstances", denied(DenyReason::Content)),
    ])
}

reviewed_deferrals! {
    "CreateAppInstance" => Requires(&["Name", "ClientRequestToken"], "Creates an Amazon Chime SDK messaging AppInstance under an AWS account. Only SDK messaging customers use this API. CreateAppInstance supports idempotency behavior as described in the AWS API Standard. identity"),
    "CreateAppInstanceAdmin" => Requires(&["AppInstanceAdminArn", "AppInstanceArn"], "Promotes an AppInstanceUser or AppInstanceBot to an AppInstanceAdmin . The promoted entity can perform the following actions. ChannelModerator actions across all channels in the AppInstance . DeleteChannelMessage actions. Only an…"),
    "CreateAppInstanceBot" => Requires(&["AppInstanceArn", "ClientRequestToken", "Configuration"], "Creates a bot under an Amazon Chime AppInstance . The request consists of a unique Configuration and Name for that bot."),
    "CreateAppInstanceUser" => Requires(&["AppInstanceArn", "AppInstanceUserId", "Name", "ClientRequestToken"], "Creates a user under an Amazon Chime AppInstance . The request consists of a unique appInstanceUserId and Name for that user."),
    "DeleteAppInstance" => Requires(&["AppInstanceArn"], "Deletes an AppInstance and all associated data asynchronously."),
    "DeleteAppInstanceAdmin" => Requires(&["AppInstanceAdminArn", "AppInstanceArn"], "Demotes an AppInstanceAdmin to an AppInstanceUser or AppInstanceBot . This action does not delete the user."),
    "DeleteAppInstanceBot" => Requires(&["AppInstanceBotArn"], "Deletes an AppInstanceBot ."),
    "DeleteAppInstanceUser" => Requires(&["AppInstanceUserArn"], "Deletes an AppInstanceUser ."),
    "DeregisterAppInstanceUserEndpoint" => Requires(&["AppInstanceUserArn", "EndpointId"], "Deregisters an AppInstanceUserEndpoint ."),
    "DescribeAppInstanceAdmin" => Requires(&["AppInstanceAdminArn", "AppInstanceArn"], "Returns the full details of an AppInstanceAdmin ."),
    "DescribeAppInstanceUserEndpoint" => Requires(&["AppInstanceUserArn", "EndpointId"], "Returns the full details of an AppInstanceUserEndpoint ."),
    "GetAppInstanceRetentionSettings" => Requires(&["AppInstanceArn"], "Gets the retention settings for an AppInstance ."),
    "ListAppInstanceAdmins" => Requires(&["AppInstanceArn"], "Returns a list of the administrators in the AppInstance ."),
    "ListAppInstanceUserEndpoints" => Requires(&["AppInstanceUserArn"], "Lists all the AppInstanceUserEndpoints created under a single AppInstanceUser ."),
    "ListTagsForResource" => Requires(&["ResourceARN"], "Lists the tags applied to an Amazon Chime SDK identity resource."),
    "PutAppInstanceRetentionSettings" => Requires(&["AppInstanceArn", "AppInstanceRetentionSettings"], "Sets the amount of time in days that a given AppInstance retains data."),
    "PutAppInstanceUserExpirationSettings" => Requires(&["AppInstanceUserArn"], "Sets the number of days before the AppInstanceUser is automatically deleted. A background process deletes expired AppInstanceUsers within 6 hours of expiration. Actual deletion times may vary. Expired AppInstanceUsers that have…"),
    "RegisterAppInstanceUserEndpoint" => Requires(&["AppInstanceUserArn", "Type", "ResourceArn", "EndpointAttributes", "ClientRequestToken"], "Registers an endpoint under an Amazon Chime AppInstanceUser . The endpoint receives messages for a user. For push notifications, the endpoint is a mobile device used to receive mobile push notifications for a user."),
    "TagResource" => Requires(&["ResourceARN", "Tags"], "Applies the specified tags to the specified Amazon Chime SDK identity resource."),
    "UntagResource" => Requires(&["ResourceARN", "TagKeys"], "Removes the specified tags from the specified Amazon Chime SDK identity resource."),
    "UpdateAppInstance" => Requires(&["AppInstanceArn", "Name", "Metadata"], "Updates AppInstance metadata."),
    "UpdateAppInstanceBot" => Requires(&["AppInstanceBotArn", "Name", "Metadata"], "Updates the name and metadata of an AppInstanceBot ."),
    "UpdateAppInstanceUser" => Requires(&["AppInstanceUserArn", "Name", "Metadata"], "Updates the details of an AppInstanceUser . You can update names and metadata."),
    "UpdateAppInstanceUserEndpoint" => Requires(&["AppInstanceUserArn", "EndpointId"], "Updates the details of an AppInstanceUserEndpoint . You can update the name and AllowMessage values."),
}
