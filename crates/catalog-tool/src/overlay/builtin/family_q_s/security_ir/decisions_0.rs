service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns currently configured tags on a resource.",
    }
    deny {
        Mutating => [
            CancelMembership, CreateCase, CreateCaseComment, CreateMembership, SendFeedback,
            TagResource, UntagResource, UpdateCase, UpdateCaseComment, UpdateCaseStatus,
            UpdateMembership, UpdateResolverType,
        ],
        Content => [GetCase, GetCaseAttachmentDownloadUrl, GetCaseAttachmentUploadUrl, ListCases],
    }
}
