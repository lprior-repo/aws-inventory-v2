service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns a list of the tags associated with a signing profile resource.",
    }
    deny {
        Mutating => [
            AddProfilePermission, CancelSigningProfile, PutSigningProfile, RemoveProfilePermission,
            RevokeSignature, RevokeSigningProfile, StartSigningJob, TagResource, UntagResource,
        ],
        ReferenceData => [ListSigningPlatforms],
    }
}
