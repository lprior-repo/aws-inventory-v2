service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Displays the tags associated with a canary or group.",
    }
    deny {
        Mutating => [
            AssociateResource, CreateCanary, CreateGroup, DeleteCanary, DeleteGroup,
            DisassociateResource, StartCanary, StartCanaryDryRun, StopCanary, TagResource,
            UntagResource, UpdateCanary,
        ],
        Content => [DescribeCanaries, DescribeCanariesLastRun, GetCanary, GetCanaryRuns],
        ReferenceData => [DescribeRuntimeVersions],
    }
}
