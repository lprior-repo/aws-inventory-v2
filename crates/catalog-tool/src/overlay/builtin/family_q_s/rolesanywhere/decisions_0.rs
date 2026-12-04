use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags attached to the resource. Required permissions: rolesanywhere:ListTagsForResource .",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateProfile",
            "CreateTrustAnchor",
            "DeleteAttributeMapping",
            "DeleteCrl",
            "DeleteProfile",
            "DeleteTrustAnchor",
            "DisableCrl",
            "DisableProfile",
            "DisableTrustAnchor",
            "EnableCrl",
            "EnableProfile",
            "EnableTrustAnchor",
            "ImportCrl",
            "PutAttributeMapping",
            "PutNotificationSettings",
            "ResetNotificationSettings",
            "TagResource",
            "UntagResource",
            "UpdateCrl",
            "UpdateProfile",
            "UpdateTrustAnchor",
        ],
    )],
};
