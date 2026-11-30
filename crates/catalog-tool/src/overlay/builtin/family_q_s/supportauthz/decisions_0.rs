use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAction",
            "Required selectors action are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members action, service, description. Pinned purpose: Retrieves the description of a specific support action.",
        ),
        (
            "GetSupportPermit",
            "Required selectors supportPermitIdentifier are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members name, arn, description, permit, status, signingKeyInfo, createdAt, supportCaseDisplayId, tags. Pinned purpose: Retrieves the details of a support permit by its ARN or name.",
        ),
        (
            "ListActions",
            "Required selectors service are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members actionSummaries, nextToken. Pinned purpose: Lists available support actions for a specified AWS service. Use pagination to ensure that the operation returns quickly and successfully.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags associated with a support permit resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateSupportPermit",
                "DeleteSupportPermit",
                "RejectSupportPermitRequest",
                "TagResource",
                "UntagResource",
            ],
        ),
        (
            DenyReason::Secret,
            &["ListSupportPermitRequests", "ListSupportPermits"],
        ),
    ],
};
