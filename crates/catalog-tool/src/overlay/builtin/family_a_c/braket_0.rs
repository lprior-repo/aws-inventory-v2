use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CancelJob",
            deferred_missing_binding(&["jobArn"], "Cancels an Amazon Braket hybrid job."),
        ),
        (
            "CancelQuantumTask",
            deferred_missing_binding(
                &["quantumTaskArn", "clientToken"],
                "Cancels the specified task.",
            ),
        ),
        (
            "CreateJob",
            deferred_missing_binding(
                &[
                    "clientToken",
                    "algorithmSpecification",
                    "outputDataConfig",
                    "jobName",
                    "roleArn",
                    "instanceConfig",
                    "deviceConfig",
                ],
                "Creates an Amazon Braket hybrid job.",
            ),
        ),
        (
            "CreateQuantumTask",
            deferred_missing_binding(
                &[
                    "clientToken",
                    "deviceArn",
                    "shots",
                    "outputS3Bucket",
                    "outputS3KeyPrefix",
                    "action",
                ],
                "Creates a quantum task.",
            ),
        ),
        (
            "CreateSpendingLimit",
            deferred_missing_binding(
                &["clientToken", "deviceArn", "spendingLimit"],
                "Creates a spending limit for a specified quantum device. Spending limits help you control costs by setting maximum amounts that can be spent on quantum computing tasks within a specified time period. Simulators do not support…",
            ),
        ),
        (
            "DeleteSpendingLimit",
            deferred_missing_binding(
                &["spendingLimitArn"],
                "Deletes an existing spending limit. This operation permanently removes the spending limit and cannot be undone. After deletion, the associated device becomes unrestricted for spending.",
            ),
        ),
        (
            "GetDevice",
            deferred_missing_binding(
                &["deviceArn"],
                "Retrieves the devices available in Amazon Braket. For backwards compatibility with older versions of BraketSchemas, OpenQASM information is omitted from GetDevice API calls. To get this information the user-agent needs to present…",
            ),
        ),
        (
            "GetJob",
            deferred_missing_binding(
                &["jobArn"],
                "Retrieves the specified Amazon Braket hybrid job.",
            ),
        ),
        (
            "GetQuantumTask",
            deferred_missing_binding(&["quantumTaskArn"], "Retrieves the specified quantum task."),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Shows the tags associated with this resource.",
            ),
        ),
        (
            "SearchDevices",
            deferred(
                "Requires filters, a list of SearchDevicesFilter structures. An unfiltered search needs an empty structure-list; FixedValue currently supports only scalar values and string lists, not a typed empty structure-list.",
            ),
        ),
        (
            "SearchJobs",
            deferred_missing_binding(
                &["filters"],
                "Searches for Amazon Braket hybrid jobs that match the specified filter values.",
            ),
        ),
        (
            "SearchQuantumTasks",
            deferred_missing_binding(
                &["filters"],
                "Searches for tasks that match the specified filter values.",
            ),
        ),
        (
            "SearchSpendingLimits",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is spendingLimits; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Searches and lists spending limits based on specified filters. This operation supports pagination and allows filtering by various criteria to find specific spending limits. We recommend using pagination to ensure that the…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Add a tag to the specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["resourceArn", "tagKeys"], "Remove tags from a resource."),
        ),
        (
            "UpdateSpendingLimit",
            deferred_missing_binding(
                &["spendingLimitArn", "clientToken"],
                "Updates an existing spending limit. You can modify the spending amount or time period. Changes take effect immediately.",
            ),
        ),
    ])
}
