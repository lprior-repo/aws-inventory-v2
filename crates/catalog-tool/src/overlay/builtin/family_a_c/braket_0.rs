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
            OperationOverlay {
                ..read(
                    "spendingLimits",
                    Identity::Arn(path("spendingLimitArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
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
