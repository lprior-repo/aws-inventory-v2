service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns the tags that are associated with the AWS re:Post Private resource specified by the resourceArn. The only resource that can be tagged is a private re:Post.",
    }
    deny {
        Mutating => [
            BatchAddChannelRoleToAccessors, BatchAddRole, BatchRemoveChannelRoleFromAccessors,
            BatchRemoveRole, CreateChannel, CreateSpace, DeleteSpace, DeregisterAdmin,
            RegisterAdmin, SendInvites, TagResource, UntagResource, UpdateChannel, UpdateSpace,
        ],
    }
}
