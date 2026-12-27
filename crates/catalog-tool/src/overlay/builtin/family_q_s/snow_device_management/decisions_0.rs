service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns a list of tags for a managed device or task.",
    }
    deny {
        Mutating => [CancelTask, CreateTask, TagResource, UntagResource],
    }
}
