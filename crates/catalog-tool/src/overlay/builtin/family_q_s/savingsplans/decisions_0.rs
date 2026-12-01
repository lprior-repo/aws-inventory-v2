use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeSavingsPlanRates",
            "Required selectors savingsPlanId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members savingsPlanId, searchResults, nextToken. Pinned purpose: Describes the rates for a specific, existing Savings Plan.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.",
        ),
        (
            "ReturnSavingsPlan",
            "Required selectors savingsPlanId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members savingsPlanId. Pinned purpose: Returns the specified Savings Plan.",
        ),
    ],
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
