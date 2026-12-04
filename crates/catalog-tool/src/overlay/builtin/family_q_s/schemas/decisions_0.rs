use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetResourcePolicy",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Policy, RevisionId. Pinned request/ownership contract: Retrieves the resource-based policy attached to a given registry.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Get tags for resource.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateDiscoverer",
            "CreateRegistry",
            "CreateSchema",
            "DeleteDiscoverer",
            "DeleteRegistry",
            "DeleteResourcePolicy",
            "DeleteSchema",
            "DeleteSchemaVersion",
            "ExportSchema",
            "PutCodeBinding",
            "PutResourcePolicy",
            "StartDiscoverer",
            "StopDiscoverer",
            "TagResource",
            "UntagResource",
            "UpdateDiscoverer",
            "UpdateRegistry",
            "UpdateSchema",
        ],
    )],
};
