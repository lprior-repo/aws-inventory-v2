use super::policy;

reviewed_service! {
    "ivschat", vec![
        (
            "ListRooms",
            policy::tagged_listing_for(
                "rooms",
                policy::arn("arn")?,
                policy::NEXT_LOWER,
                "tags",
                &["arn"],
            )?,
        ),
        (
            "ListLoggingConfigurations",
            policy::tagged_listing_for(
                "loggingConfigurations",
                policy::arn("arn")?,
                policy::NEXT_LOWER,
                "tags",
                &["arn"],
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
