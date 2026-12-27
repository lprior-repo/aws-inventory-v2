service_decisions! {
    defer {}
    deny {
        Mutating => [DescribeTopicRefreshSchedule],
        Content => [
            GenerateEmbedUrlForAnonymousUser, GenerateEmbedUrlForRegisteredUser,
            GenerateEmbedUrlForRegisteredUserWithIdentity, GetDashboardEmbedUrl, GetSessionEmbedUrl,
        ],
    }
}
