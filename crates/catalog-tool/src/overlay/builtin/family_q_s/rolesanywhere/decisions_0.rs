service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags attached to the resource. Required permissions: rolesanywhere:ListTagsForResource .",
    }
    deny {
        Mutating => [
            CreateProfile, CreateTrustAnchor, DeleteAttributeMapping, DeleteCrl, DeleteProfile,
            DeleteTrustAnchor, DisableCrl, DisableProfile, DisableTrustAnchor, EnableCrl,
            EnableProfile, EnableTrustAnchor, ImportCrl, PutAttributeMapping,
            PutNotificationSettings, ResetNotificationSettings, TagResource, UntagResource,
            UpdateCrl, UpdateProfile, UpdateTrustAnchor,
        ],
    }
}
