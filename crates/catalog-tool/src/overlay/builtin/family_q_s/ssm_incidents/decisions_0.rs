service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags that are attached to the specified response plan or incident.",
    }
    deny {
        Mutating => [
            CreateReplicationSet, CreateResponsePlan, CreateTimelineEvent, DeleteIncidentRecord,
            DeleteReplicationSet, DeleteResourcePolicy, DeleteResponsePlan, DeleteTimelineEvent,
            PutResourcePolicy, StartIncident, TagResource, UntagResource, UpdateDeletionProtection,
            UpdateIncidentRecord, UpdateRelatedItems, UpdateReplicationSet, UpdateResponsePlan,
            UpdateTimelineEvent,
        ],
    }
}
