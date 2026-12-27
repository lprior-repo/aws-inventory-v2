service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags for a resource.",
    }
    deny {
        Mutating => [
            CreateCluster, CreateControlPanel, CreateRoutingControl, CreateSafetyRule,
            DeleteCluster, DeleteControlPanel, DeleteRoutingControl, DeleteSafetyRule, TagResource,
            UntagResource, UpdateCluster, UpdateControlPanel, UpdateRoutingControl,
            UpdateSafetyRule,
        ],
    }
}
