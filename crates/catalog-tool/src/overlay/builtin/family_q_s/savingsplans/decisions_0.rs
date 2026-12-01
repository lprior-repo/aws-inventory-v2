use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.",
    )],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateSavingsPlan",
                "DeleteQueuedSavingsPlan",
                "TagResource",
                "UntagResource",
            ],
        ),
        (
            DenyReason::ReferenceData,
            &[
                "DescribeSavingsPlansOfferingRates",
                "DescribeSavingsPlansOfferings",
            ],
        ),
    ],
};
