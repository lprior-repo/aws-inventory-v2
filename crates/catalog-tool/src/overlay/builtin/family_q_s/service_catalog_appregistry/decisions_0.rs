use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetConfiguration",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members configuration. Pinned request/ownership contract: Retrieves a TagKey configuration from an account.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags on the resource.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateAttributeGroup",
            "AssociateResource",
            "CreateApplication",
            "CreateAttributeGroup",
            "DeleteApplication",
            "DeleteAttributeGroup",
            "DisassociateAttributeGroup",
            "DisassociateResource",
            "PutConfiguration",
            "TagResource",
            "UntagResource",
            "UpdateApplication",
            "UpdateAttributeGroup",
        ],
    )],
};
