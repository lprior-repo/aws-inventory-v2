service_decisions! {
    defer {}
    deny {
        ReferenceData => [ListPluginTypeMetadata],
        Mutating => [
            PutFeedback, PutGroup, StartDataSourceSyncJob, StopDataSourceSyncJob, TagResource,
            UntagResource, UpdateApplication, UpdateChatControlsConfiguration,
            UpdateChatResponseConfiguration, UpdateDataAccessor, UpdateDataSource, UpdateIndex,
            UpdatePlugin, UpdateRetriever, UpdateSubscription, UpdateUser, UpdateWebExperience,
        ],
        Content => [SearchRelevantContent],
    }
}
