use super::support::*;

plans! { part_0 {
    ("SearchDevices", deferred("Requires filters, a list of SearchDevicesFilter structures. An unfiltered search needs an empty structure-list; FixedValue currently supports only scalar values and string lists, not a typed empty structure-list.")),
    ("SearchSpendingLimits", project!(
            super::regional_arn("spendingLimits", "spendingLimitArn", Some(("nextToken", "nextToken")))?, [])),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CancelJob, CancelQuantumTask, CreateJob, CreateQuantumTask, CreateSpendingLimit,
    DeleteSpendingLimit, GetDevice, GetJob, GetQuantumTask, ListTagsForResource, SearchJobs,
    SearchQuantumTasks, TagResource, UntagResource, UpdateSpendingLimit,
}
