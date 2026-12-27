use super::policy;

reviewed_service! {
    "ivschat", vec![
        (
            "ListRooms",
            listing!(
                "rooms", policy::arn("arn")?, policy::NEXT_LOWER, &["arn"], tags: "tags",
            )?,
        ),
        (
            "ListLoggingConfigurations",
            listing!(
                "loggingConfigurations", policy::arn("arn")?, policy::NEXT_LOWER, &["arn"],
                tags: "tags",
            )?,
        ),
    ];
    defer "Room and logging-configuration summaries are metadata. Messaging, user disconnect and token creation mutate/disclose capabilities. Remaining detail paths are not approved." => [GetLoggingConfiguration GetRoom ListTagsForResource];
    Mutating => [
        CreateChatToken CreateLoggingConfiguration CreateRoom DeleteLoggingConfiguration DeleteMessage
        DeleteRoom DisconnectUser SendEvent TagResource UntagResource UpdateLoggingConfiguration
        UpdateRoom
    ];
}
