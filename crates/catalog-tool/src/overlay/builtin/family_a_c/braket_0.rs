use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "SearchDevices",
            deferred(
                "Requires filters, a list of SearchDevicesFilter structures. An unfiltered search needs an empty structure-list; FixedValue currently supports only scalar values and string lists, not a typed empty structure-list.",
            ),
        ),
        (
            "SearchSpendingLimits",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is spendingLimits; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Searches and lists spending limits based on specified filters. This operation supports pagination and allows filtering by various criteria to find specific spending limits. We recommend using pagination to ensure that the…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CancelJob",
    "CancelQuantumTask",
    "CreateJob",
    "CreateQuantumTask",
    "CreateSpendingLimit",
    "DeleteSpendingLimit",
    "GetDevice",
    "GetJob",
    "GetQuantumTask",
    "ListTagsForResource",
    "SearchJobs",
    "SearchQuantumTasks",
    "TagResource",
    "UntagResource",
    "UpdateSpendingLimit",
];
