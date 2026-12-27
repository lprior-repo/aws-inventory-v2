service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags that you associated with the specified resource.",
    }
    deny {
        Mutating => [
            AssociateProfile, AssociateResourceToProfile, CreateProfile, DeleteProfile,
            DisassociateProfile, DisassociateResourceFromProfile, TagResource, UntagResource,
            UpdateProfileAssociation, UpdateProfileResourceAssociation,
        ],
    }
}
