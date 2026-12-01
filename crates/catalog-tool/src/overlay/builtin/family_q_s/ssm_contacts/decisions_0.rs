use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListPageReceipts",
            "receipt identity requires ReceiptTime; timestamp identity representation is unsupported",
        ),
        (
            "ListRotationShifts",
            "Computed shifts over a supplied time range are not stored inventory; the shift type alone does not identify a shift.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags of a contact, escalation plan, rotation, or on-call schedule.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AcceptPage",
            "CreateContact",
            "CreateContactChannel",
            "CreateRotation",
            "CreateRotationOverride",
            "DeleteContact",
            "DeleteContactChannel",
            "DeleteRotation",
            "DeleteRotationOverride",
            "PutContactPolicy",
            "SendActivationCode",
            "StartEngagement",
            "StopEngagement",
            "TagResource",
            "UntagResource",
            "UpdateContact",
            "UpdateContactChannel",
            "UpdateRotation",
        ],
    )],
};
