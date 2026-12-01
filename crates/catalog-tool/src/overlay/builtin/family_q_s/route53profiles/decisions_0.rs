use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetProfile",
            "Required selectors ProfileId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Profile. Pinned purpose: Returns information about a specified Route 53 Profile, such as whether whether the Profile is shared, and the current status of the Profile.",
        ),
        (
            "GetProfileAssociation",
            "Required selectors ProfileAssociationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProfileAssociation. Pinned purpose: Retrieves a Route 53 Profile association for a VPC. A VPC can have up to two Profile associations, and a Profile can be associated with up to 1,000 VPCs.",
        ),
        (
            "GetProfileResourceAssociation",
            "Required selectors ProfileResourceAssociationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProfileResourceAssociation. Pinned purpose: Returns information about a specified Route 53 Profile resource association.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags that you associated with the specified resource.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateProfile",
            "AssociateResourceToProfile",
            "CreateProfile",
            "DeleteProfile",
            "DisassociateProfile",
            "DisassociateResourceFromProfile",
            "TagResource",
            "UntagResource",
            "UpdateProfileAssociation",
            "UpdateProfileResourceAssociation",
        ],
    )],
};
