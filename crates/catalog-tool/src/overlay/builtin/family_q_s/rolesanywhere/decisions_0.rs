use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetCrl",
            "Required selectors crlId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members crl. Pinned purpose: Gets a certificate revocation list (CRL). Required permissions: rolesanywhere:GetCrl .",
        ),
        (
            "GetProfile",
            "Required selectors profileId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members profile. Pinned purpose: Gets a profile. Required permissions: rolesanywhere:GetProfile .",
        ),
        (
            "GetSubject",
            "Required selectors subjectId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members subject. Pinned purpose: Gets a subject , which associates a certificate identity with authentication attempts. The subject stores auditing information such as the status of the last authentication attempt, the certificate data used in the attempt, and the last time the asso",
        ),
        (
            "GetTrustAnchor",
            "Required selectors trustAnchorId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members trustAnchor. Pinned purpose: Gets a trust anchor. Required permissions: rolesanywhere:GetTrustAnchor .",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags attached to the resource. Required permissions: rolesanywhere:ListTagsForResource .",
        ),
    ],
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
